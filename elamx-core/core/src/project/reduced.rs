//! `.elamxb`: the reduced input file the batch mode takes.
//! Reference: eLamX2/ReducedInput/src/de/elamx/reducedinput/ReducedInputHandler.java
//!
//! Not a second file format so much as a shorthand for writing analyses by
//! hand. A `.elamx` is what the program saves; a `.elamxb` is what someone
//! types to ask it a question - materials once, load cases once by name, and
//! then analyses that refer to them.
//!
//! Three things it does that the saved format does not, and they are the whole
//! reason it exists:
//!
//! - **A load case is an object.** It is written once and referred to by name
//!   from a calculation, a buckling analysis and a last-ply-failure analysis,
//!   so the same load is not typed three times and cannot drift between them.
//! - **A material may carry a second set of elastic constants for buckling.**
//!   `<buckling>` inside `<material>` gives degraded moduli, and any laminate
//!   using such a material gets a SECOND laminate built from them, which is
//!   what the buckling analyses then run on.
//! - **Defaults come from the material.** A layer with no thickness and no
//!   criterion takes the material's.
//!
//! The original parses this with SAX rather than DOM, and its own comment says
//! why: the meaning depends on the ORDER of the blocks. That is preserved here
//! by walking the document in order rather than by looking things up.

use super::naming;
use super::read::ReadError;
use super::web_extension::ImportNotice;
use super::{NamedBuckling, NamedCalculation, NamedLastPlyFailure, Project, ProjectLaminate};
use crate::clt::{CltLaminate, LastPlyFailureInput, Loads, Strains};
use crate::model::{Laminate, Layer, Material};
use crate::plate::{BoundaryCondition, BucklingInput, DMatrixKind};
use roxmltree::Node;
use std::collections::HashMap;
use uuid::Uuid;

type Result<T> = std::result::Result<T, ReadError>;

/// A load case, which in this format is named and shared.
#[derive(Debug, Clone, Default)]
struct LoadCase {
    name: String,
    loads: Loads,
    /// Which of `n_x, n_y, n_xy, m_x, m_y, m_xy` the file gives. An analysis
    /// that needs a missing one refuses rather than taking a zero for it.
    given: [bool; 6],
    keep_hygrothermal_constant: bool,
    transverse: crate::detail::interlaminar::TransverseForces,
    /// The ultimate-load factor. Only the last-ply-failure analysis reads it,
    /// as its `j_a`; a plain calculation ignores it.
    ul_factor: Option<f64>,
}

impl LoadCase {
    /// That the first `count` load components are given.
    fn require(&self, count: usize) -> Result<()> {
        match self.given.iter().take(count).position(|given| !given) {
            None => Ok(()),
            Some(i) => Err(missing(&format!("Lastfall '{}'", self.name), COMPONENTS[i])),
        }
    }
}

const COMPONENTS: [&str; 6] = ["n_x", "n_y", "n_xy", "m_x", "m_y", "m_xy"];

/// What the document has defined so far, by the names it refers to it with.
#[derive(Default)]
struct Definitions {
    materials: HashMap<String, MaterialEntry>,
    /// Every material of the project by its id, the degraded ones included.
    by_id: HashMap<String, Material>,
    /// Id of a material -> id of its degraded twin.
    degraded: HashMap<String, String>,
    /// Deliberately not cleared per laminate: the original keeps one map for
    /// the whole document, so a later laminate may use an earlier one's case.
    load_cases: HashMap<String, LoadCase>,
}

impl Definitions {
    fn add_material(&mut self, node: Node, project: &mut Project) -> Result<()> {
        let entry = read_material(node, &mut project.import_notices)?;
        for material in std::iter::once(&entry.material).chain(&entry.buckling) {
            project.materials.push(material.clone());
            self.by_id.insert(material.id.clone(), material.clone());
        }
        if let Some(buckling) = &entry.buckling {
            self.degraded.insert(entry.material.id.clone(), buckling.id.clone());
        }
        self.materials.insert(entry.material.name.trim().to_string(), entry);
        Ok(())
    }
}

/// What a material contributes beyond itself: the defaults its layers inherit
/// and the degraded twin its buckling analyses use.
struct MaterialEntry {
    material: Material,
    thickness: Option<f64>,
    criteria: Criteria,
    buckling: Option<Material>,
}

/// The criteria a layer or a material names; a layer takes from its material
/// what it does not name itself.
#[derive(Default)]
struct Criteria {
    first: Option<String>,
    level: Option<f64>,
    second: Option<String>,
    second_level: Option<f64>,
}

impl Criteria {
    /// Whether `tag` belongs here; it is read then.
    fn read(&mut self, tag: &str, node: Node, context: &str) -> Result<bool> {
        let level = || super::read::criterion_level(Some(&text(node)), context).map(Some);
        match tag {
            "criterion" => self.first = Some(super::read::criterion(&text(node), context)?),
            "criterion_level" => self.level = level()?,
            "criterion2" => self.second = Some(super::read::criterion(&text(node), context)?),
            "criterion2_level" => self.second_level = level()?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn apply(&self, material: &Criteria, layer: &mut Layer) {
        layer.criterion_id = self.first.clone().or_else(|| material.first.clone());
        layer.criterion_level = self.level.or(material.level).unwrap_or(1.0);
        if let Some(second) = self.second.as_ref().or(material.second.as_ref()) {
            layer.extra_criteria = vec![second.clone()];
            if let Some(level) = self.second_level.or(material.second_level).filter(|level| *level != 1.0) {
                layer.extra_levels = vec![level];
            }
        }
    }
}

/// Reads a `.elamxb` into the same `Project` a `.elamx` reads into.
///
/// The result is an ordinary project: there is nothing reduced about it once it
/// is open, which is the point - the shorthand is for writing, not for holding.
pub fn read_elamxb(xml: &str) -> Result<Project> {
    let doc = super::read::parse_document(xml)?;
    let root = doc.root_element();
    if root.tag_name().name() != "elamx" {
        return Err(ReadError::NotAnElamxFile);
    }

    let mut project = Project {
        version: root.attribute("version").unwrap_or("1").to_string(),
        ..Default::default()
    };

    let mut definitions = Definitions::default();
    for node in root.children().filter(Node::is_element) {
        match node.tag_name().name().to_lowercase().as_str() {
            "materials" | "laminates" => {
                for child in node.children().filter(Node::is_element) {
                    read_top_level(child, &mut definitions, &mut project)?;
                }
            }
            // A material or a laminate written at the top level, without the
            // wrapper the example file uses. The SAX handler never looks at the
            // nesting, so both spellings work there and both work here.
            _ => read_top_level(node, &mut definitions, &mut project)?,
        }
    }

    Ok(project)
}

fn read_top_level(node: Node, definitions: &mut Definitions, project: &mut Project) -> Result<()> {
    match node.tag_name().name().to_lowercase().as_str() {
        "material" => definitions.add_material(node, project),
        "laminate" => read_laminate(node, definitions, project),
        _ => {
            ignored(node, &mut project.import_notices);
            Ok(())
        }
    }
}

/// eLamX lists what it does not understand after opening such a file
/// (bd8e500): in an input typed by hand it is a typing error.
fn ignored(node: Node, notices: &mut Vec<ImportNotice>) {
    let parent = node.parent_element().map_or("elamx", |p| p.tag_name().name());
    let notice = ImportNotice::IgnoredElement {
        parent: parent.to_string(),
        element: node.tag_name().name().to_string(),
    };
    // The list is short: distinct tags, not occurrences.
    if !notices.contains(&notice) {
        notices.push(notice);
    }
}

fn missing(context: &str, what: &str) -> ReadError {
    ReadError::Missing { context: context.to_string(), what: what.to_string() }
}

/// The name everything refers to an element by.
fn required_name(node: Node, kind: &str) -> Result<String> {
    node.attribute("name").map(str::to_string).ok_or_else(|| missing(kind, "name"))
}

fn read_material(node: Node, notices: &mut Vec<ImportNotice>) -> Result<MaterialEntry> {
    let name = required_name(node, "Material")?;
    let mut given = Vec::new();
    let mut material = Material::new(Uuid::new_v4().to_string(), &name, 0.0, 0.0, 0.0, 0.0, 0.0);
    // Every material in the original starts with the registered criterion
    // parameters at their defaults and only then reads the file (see the
    // `Material` constructor). A reduced input names very few of them - the
    // example file gives FMC's two and nothing else - so without this a Puck
    // calculation on such a material would ask for a value that the original
    // has and this crate does not.
    material.additional_values = crate::failure::default_additional_values();
    let mut thickness = None;
    let mut criteria = Criteria::default();
    let mut buckling_node = None;

    for child in node.children().filter(Node::is_element) {
        let tag = child.tag_name().name().to_lowercase();
        if tag == "buckling" {
            buckling_node = Some(child);
            continue;
        }
        if criteria.read(&tag, child, &format!("Material '{name}'"))? {
            continue;
        }
        let value = number(child, &name)?;
        given.push(tag.clone());
        match tag.as_str() {
            "epar" => material.e_par = value,
            "enor" => material.e_nor = value,
            "nue12" => material.nue12 = value,
            "g" => material.g = value,
            "g13" => material.g13 = value,
            "g23" => material.g23 = value,
            "rho" => material.rho = value,
            "alphatpar" => material.alpha_t_par = value,
            "alphatnor" => material.alpha_t_nor = value,
            "betapar" => material.beta_par = value,
            "betanor" => material.beta_nor = value,
            "rparten" => material.r_par_ten = value,
            "rparcom" => material.set_r_par_com(value),
            "rnorten" => material.r_nor_ten = value,
            "rnorcom" => material.set_r_nor_com(value),
            "rshear" => material.set_r_shear(value),
            "thickness" => thickness = Some(value),
            // The criterion parameters, under the short names this format uses
            // rather than the fully qualified ones a saved file writes.
            "fmc.muesp" => add(&mut material, crate::failure::FMC_MUE_SP, value),
            "fmc.m" => add(&mut material, crate::failure::FMC_M, value),
            "puck.a0" => add(&mut material, crate::failure::A0, value),
            "puck.pspz" => add(&mut material, crate::failure::PSPZ, value),
            "puck.pspd" => add(&mut material, crate::failure::PSPD, value),
            "puck.lambda_min" => add(&mut material, crate::failure::LAMBDA_MIN, value),
            "tsai_wu.f12star" => add(&mut material, crate::failure::F12_STAR, value),
            "r13" => add(&mut material, crate::model::R13, value),
            "r23" => add(&mut material, crate::model::R23, value),
            "r33t" => add(&mut material, crate::model::R33T, value),
            _ => ignored(child, notices),
        }
    }
    for what in ["Epar", "Enor", "nue12", "G", "rho"] {
        if !given.contains(&what.to_lowercase()) {
            return Err(missing(&format!("Material '{name}'"), what));
        }
    }

    // The degraded twin: a copy of everything, with only the elastic constants
    // that are given replaced. It is a material of its own in the project, so
    // that what the buckling analysis ran on can be read back.
    let buckling = buckling_node
        .map(|child| -> Result<Material> {
            let mut degraded = material.clone();
            degraded.id = Uuid::new_v4().to_string();
            degraded.name = format!("{name} Buckling");
            for value_node in child.children().filter(Node::is_element) {
                let value = number(value_node, &degraded.name)?;
                match value_node.tag_name().name().to_lowercase().as_str() {
                    "epar" => degraded.e_par = value,
                    "enor" => degraded.e_nor = value,
                    "nue12" => degraded.nue12 = value,
                    "g" => degraded.g = value,
                    "g13" => degraded.g13 = value,
                    "g23" => degraded.g23 = value,
                    _ => ignored(value_node, notices),
                }
            }
            Ok(degraded)
        })
        .transpose()?;

    Ok(MaterialEntry {
        material,
        thickness,
        criteria,
        buckling,
    })
}

fn add(material: &mut Material, key: &str, value: f64) {
    material.additional_values.insert(key.to_string(), value);
}

fn read_laminate(
    node: Node,
    definitions: &mut Definitions,
    project: &mut Project,
) -> Result<()> {
    let name = required_name(node, "Laminat")?;
    let mut laminate = Laminate::new(Uuid::new_v4().to_string(), &name);
    laminate.offset = match node.attribute("offset").map(str::trim) {
        None | Some("") => 0.0,
        Some(raw) => super::read::finite(raw).ok_or_else(|| ReadError::NotANumber {
            context: format!("Laminat '{name}', offset"),
            text: raw.to_string(),
        })?,
    };
    laminate.symmetric = flag(node.attribute("symmetric"));
    laminate.with_middle_layer = flag(node.attribute("with_middle_layer"));
    laminate.invert_z = flag(node.attribute("invert_z"));

    let mut entry = ProjectLaminate {
        laminate,
        calculations: Vec::new(),
        bucklings: Vec::new(),
        last_ply_failures: Vec::new(),
        pressure_vessels: Vec::new(),
        deformations: Vec::new(),
        vibrations: Vec::new(),
        spring_ins: Vec::new(),
        cutouts: Vec::new(),
        bolted_joints: Vec::new(),
        bonded_joints: Vec::new(),
        profiles: Vec::new(),
        unsupported_modules: Vec::new(),
    };
    // Built at the first buckling analysis, not here: the original copies the
    // laminate at that moment, so it contains the layers read SO FAR.
    let mut buckling_entry: Option<ProjectLaminate> = None;
    let mut needs_buckling_laminate = false;

    for child in node.children().filter(Node::is_element) {
        match child.tag_name().name().to_lowercase().as_str() {
            "layer" => {
                let layer_name = child.attribute("name").unwrap_or("").to_string();
                let mut angle = None;
                let mut thickness = None;
                let mut material_name = String::new();
                let mut criteria = Criteria::default();
                for value_node in child.children().filter(Node::is_element) {
                    let tag = value_node.tag_name().name().to_lowercase();
                    if criteria.read(&tag, value_node, &format!("Lage '{layer_name}'"))? {
                        continue;
                    }
                    match tag.as_str() {
                        "material" => material_name = text(value_node),
                        "angle" => angle = Some(number(value_node, &layer_name)?),
                        "thickness" => thickness = Some(number(value_node, &layer_name)?),
                        _ => ignored(value_node, &mut project.import_notices),
                    }
                }

                let material = definitions.materials.get(&material_name).ok_or_else(|| {
                    ReadError::UnknownMaterial {
                        layer: layer_name.clone(),
                        material: material_name.clone(),
                    }
                })?;
                if material.buckling.is_some() {
                    needs_buckling_laminate = true;
                }

                let context = format!("Laminat '{}', Lage '{layer_name}'", entry.laminate.name);
                let mut layer = Layer::new(
                    Uuid::new_v4().to_string(),
                    &layer_name,
                    material.material.id.clone(),
                    angle.ok_or_else(|| missing(&context, "angle"))?,
                    // The material's own thickness is the default, which is
                    // what makes a stack of one repeated ply short to write.
                    thickness
                        .or(material.thickness)
                        .ok_or_else(|| missing(&context, "thickness"))?,
                );
                criteria.apply(&material.criteria, &mut layer);
                entry.laminate.layers.push(layer);
            }
            "loadcase" => {
                let case_name = required_name(child, "Lastfall")?.trim().to_string();
                let mut case = LoadCase { name: case_name.clone(), ..Default::default() };
                for value_node in child.children().filter(Node::is_element) {
                    let tag = value_node.tag_name().name().to_lowercase();
                    if tag == "keephygrothermalconstant" {
                        case.keep_hygrothermal_constant = truth(value_node, &case_name)?;
                        continue;
                    }
                    let value = number(value_node, &case_name)?;
                    if let Some(i) = COMPONENTS.iter().position(|c| *c == tag) {
                        case.given[i] = true;
                    }
                    match tag.as_str() {
                        "n_x" => case.loads.n_x = value,
                        "n_y" => case.loads.n_y = value,
                        "n_xy" => case.loads.n_xy = value,
                        "m_x" => case.loads.m_x = value,
                        "m_y" => case.loads.m_y = value,
                        "m_xy" => case.loads.m_xy = value,
                        "deltat" => case.loads.delta_t = value,
                        "deltah" => case.loads.delta_h = value,
                        "q_x" => case.transverse.q_x = value,
                        "q_y" => case.transverse.q_y = value,
                        "ul_factor" => case.ul_factor = Some(value),
                        _ => ignored(value_node, &mut project.import_notices),
                    }
                }
                definitions.load_cases.insert(case_name, case);
            }
            "calculation" => {
                let analysis_name = child.attribute("name").unwrap_or("").to_string();
                let case = referenced_case(child, &definitions.load_cases, &analysis_name)?;
                case.require(6)?;
                entry.calculations.push(NamedCalculation {
unknown: Default::default(),
                    name: analysis_name,
                    loads: case.loads,
                    strains: Strains::default(),
                    // This format cannot prescribe a strain, so every degree of
                    // freedom is load-controlled.
                    use_strain: [false; 6],
                    keep_hygrothermal_constant: case.keep_hygrothermal_constant,
                    transverse: case.transverse,
                });
            }
            "buckling" => {
                if needs_buckling_laminate && buckling_entry.is_none() {
                    buckling_entry = Some(degraded_copy(&entry, &definitions.degraded));
                }
                let analysis_name = child.attribute("name").unwrap_or("").to_string();
                let case = referenced_case(child, &definitions.load_cases, &analysis_name)?;
                let input = read_buckling(child, &case, &analysis_name, &mut project.import_notices)?;

                let target = buckling_entry.as_mut().unwrap_or(&mut entry);
                target.bucklings.push(NamedBuckling {
unknown: Default::default(),
                    name: analysis_name.clone(),
                    input: input.clone(),
                });

                // An unsymmetric laminate has no D matrix of its own, so the
                // original runs the analysis a SECOND time with the reduced
                // bending stiffness and lets the reader compare the two.
                if !is_symmetric(target, &definitions.by_id) {
                    target.bucklings.push(NamedBuckling {
unknown: Default::default(),
                        name: format!("{analysis_name} Dtilde-option"),
                        input: BucklingInput {
                            ansatz: crate::plate::Ansatz::Beam,
                            stiffeners_carry_load: false,
                            d_matrix: DMatrixKind::DTilde,
                            ..input
                        },
                    });
                }
            }
            "lastplyfailure" => {
                let analysis_name = child.attribute("name").unwrap_or("").to_string();
                let case = referenced_case(child, &definitions.load_cases, &analysis_name)?;
                case.require(6)?;
                let mut degradation_factor = None;
                let mut epsilon_crit = None;
                for value_node in child.children().filter(Node::is_element) {
                    match value_node.tag_name().name().to_lowercase().as_str() {
                        "loadcase" => {}
                        "degradationfactor" => {
                            degradation_factor = Some(number(value_node, &analysis_name)?)
                        }
                        "epsilon_crit" => {
                            epsilon_crit = Some(number(value_node, &analysis_name)?)
                        }
                        _ => ignored(value_node, &mut project.import_notices),
                    }
                }
                let input = LastPlyFailureInput {
                    loads: case.loads,
                    // The ultimate-load factor is the only place it is read.
                    j_a: case.ul_factor.unwrap_or(1.0),
                    degrade_all_on_fibre_failure: flag(
                        child.attribute("degrade_all_on_fibre_failure"),
                    ),
                    keep_hygrothermal_constant: case.keep_hygrothermal_constant,
                    degradation_factor: degradation_factor
                        .ok_or_else(|| missing(&analysis_name, "degradationFactor"))?,
                    epsilon_crit: epsilon_crit
                        .ok_or_else(|| missing(&analysis_name, "epsilon_crit"))?,
                };
                entry.last_ply_failures.push(NamedLastPlyFailure {
unknown: Default::default(),
                    name: analysis_name,
                    input,
                });
            }
            _ => ignored(child, &mut project.import_notices),
        }
    }

    project.laminates.push(entry);
    if let Some(buckling) = buckling_entry {
        project.laminates.push(buckling);
    }
    Ok(())
}

/// The laminate a buckling analysis runs on when its materials have degraded
/// twins: the same stack, the same angles, the degraded materials.
fn degraded_copy(entry: &ProjectLaminate, twin_of: &HashMap<String, String>) -> ProjectLaminate {
    let mut laminate = entry.laminate.clone();
    laminate.id = Uuid::new_v4().to_string();
    laminate.name = format!("{} Buckling", entry.laminate.name);
    for layer in &mut laminate.layers {
        if let Some(degraded) = twin_of.get(&layer.material_id) {
            layer.material_id = degraded.clone();
        }
    }
    // A copy of the STACK only: the analyses stay with the laminate they were
    // written under, and the buckling ones are added to this one as they come.
    ProjectLaminate {
        laminate,
        calculations: Vec::new(),
        bucklings: Vec::new(),
        last_ply_failures: Vec::new(),
        pressure_vessels: Vec::new(),
        deformations: Vec::new(),
        vibrations: Vec::new(),
        spring_ins: Vec::new(),
        cutouts: Vec::new(),
        bolted_joints: Vec::new(),
        bonded_joints: Vec::new(),
        profiles: Vec::new(),
        unsupported_modules: Vec::new(),
    }
}

/// Whether the stack has no bending-extension coupling worth speaking of - the
/// B-matrix test, the same one the rest of the crate uses.
fn is_symmetric(entry: &ProjectLaminate, materials: &HashMap<String, Material>) -> bool {
    match CltLaminate::new(&entry.laminate, materials) {
        Ok(clt) => clt.is_symmetric(),
        // No stiffness matrix, so no second analysis either: it is the
        // buckling itself that reports what is wrong with the laminate.
        Err(_) => true,
    }
}

fn read_buckling(
    node: Node,
    case: &LoadCase,
    name: &str,
    notices: &mut Vec<ImportNotice>,
) -> Result<BucklingInput> {
    case.require(3)?;
    let mut given = Vec::new();
    let mut input = BucklingInput {
        ansatz: crate::plate::Ansatz::Beam,
        stiffeners_carry_load: false,
        n_x: case.loads.n_x,
        n_y: case.loads.n_y,
        n_xy: case.loads.n_xy,
        ..Default::default()
    };
    let mut m = None;
    let mut n = None;
    for value_node in node.children().filter(Node::is_element) {
        let tag = value_node.tag_name().name().to_lowercase();
        given.push(tag.clone());
        match tag.as_str() {
            "loadcase" => {}
            // Without one it is the beam's, so that existing files keep their
            // results.
            "ansatz" => {
                let raw = text(value_node);
                input.ansatz = naming::ansatz_from_java(&raw.to_uppercase()).ok_or_else(|| {
                    ReadError::Unknown { context: format!("{name}/<ansatz>"), value: raw }
                })?;
            }
            "length" => input.length = number(value_node, name)?,
            "width" => input.width = number(value_node, name)?,
            "bcx" => input.bc_x = boundary(whole(value_node, name)?, name)?,
            "bcy" => input.bc_y = boundary(whole(value_node, name)?, name)?,
            "m" => m = Some(term_count(value_node, name)?),
            "n" => n = Some(term_count(value_node, name)?),
            _ => ignored(value_node, notices),
        }
    }
    for what in ["length", "width", "bcx", "bcy"] {
        if !given.iter().any(|g| g == what) {
            return Err(missing(name, what));
        }
    }
    // A file written before the term count was split in two gives only `n`.
    input.n = n.ok_or_else(|| missing(name, "n"))?;
    input.m = m.unwrap_or(input.n);
    Ok(input)
}

/// A code or a count: a number, and a whole one - see `read::whole_number`.
fn whole(node: Node, context: &str) -> Result<i64> {
    let value = number(node, context)?;
    let context = format!("{context}/<{}>", node.tag_name().name());
    super::read::whole_number(value, &context, &text(node))
}

fn term_count(node: Node, context: &str) -> Result<usize> {
    let value = whole(node, context)?;
    usize::try_from(value).map_err(|_| ReadError::NotAWholeNumber {
        context: format!("{context}/<{}>", node.tag_name().name()),
        text: text(node),
    })
}

fn boundary(code: i64, context: &str) -> Result<BoundaryCondition> {
    let index = usize::try_from(code).unwrap_or(usize::MAX);
    naming::boundary_from_index(index).ok_or_else(|| ReadError::Unknown {
        context: context.to_string(),
        value: format!("Randbedingung {code}"),
    })
}

fn referenced_case(node: Node, cases: &HashMap<String, LoadCase>, name: &str) -> Result<LoadCase> {
    let referenced = node
        .children()
        .filter(Node::is_element)
        .find(|n| n.tag_name().name().eq_ignore_ascii_case("loadcase"))
        .map(text)
        .unwrap_or_default();
    cases.get(&referenced).cloned().ok_or(ReadError::Unknown {
        context: name.to_string(),
        value: format!("Lastfall '{referenced}'"),
    })
}

fn text(node: Node) -> String {
    super::read::own_text(node).unwrap_or_default().into_owned()
}

/// Unlike an attribute, where anything but "true" is false, eLamX insists on
/// one of the two words here.
fn truth(node: Node, context: &str) -> Result<bool> {
    let raw = text(node);
    match raw.to_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(ReadError::Unknown {
            context: format!("{context}/<{}>", node.tag_name().name()),
            value: raw,
        }),
    }
}

fn number(node: Node, context: &str) -> Result<f64> {
    let raw = text(node);
    super::read::finite(&raw).ok_or_else(|| ReadError::NotANumber {
        context: format!("{context}/<{}>", node.tag_name().name()),
        text: raw,
    })
}

fn flag(value: Option<&str>) -> bool {
    // `Boolean.parseBoolean`: anything that is not "true" is false, and a
    // missing attribute is false rather than an error.
    matches!(value, Some(v) if v.eq_ignore_ascii_case("true"))
}
