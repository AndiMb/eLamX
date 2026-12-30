//! `.elamx` -> [`Project`].
//!
//! Deliberately stricter than the Java original in one respect: where
//! `LaminateLoadSaveImpl` silently substitutes Puck for a criterion it cannot
//! resolve, and the buckling hook silently substitutes the standard D matrix,
//! this reader reports the unknown name. A laminate quietly evaluated against
//! a different criterion than the file asked for is a wrong answer that looks
//! like a right one.

use super::{details, naming};
use super::{
    NamedBuckling, NamedCalculation, NamedDeformation, NamedLastPlyFailure, NamedPressureVessel,
    NamedCutout, NamedOptimization, NamedSpringIn, NamedVibration, Project, ProjectLaminate,
    RawElement,
};
use super::web_extension::{
    apply_layer_criteria, apply_optimization_shear, ImportNotice, WebExtension, WEB_EXTENSION_SCHEMA, WEB_EXTENSION_TAG,
};
use crate::failure::DEFAULT_ADDITIONAL_VALUES;
use crate::clt::{LastPlyFailureInput, Loads, PressureVesselInput, RadiusType, Strains};
use crate::micromechanics::{self, Fibre, MatrixMaterial, MicroError, MicroMechanics, Model};
use crate::model::{Laminate, Layer, Material};
use crate::plate::{
    Ansatz, BucklingInput, DeformationInput, NamedLoad, Stiffener, StiffenerDirection, StiffenerGeometry,
    VibrationInput,
};
use crate::cutout::{CutoutGeometry, CutoutInput};
use crate::optimization::{Constraint, OptimizationInput};
use crate::detail::interlaminar::TransverseForces;
use crate::spring_in::{SpringInInput, SpringInModel};
use roxmltree::{Document, Node};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum ReadError {
    /// The bytes are not well-formed XML.
    Xml(String),
    /// Well-formed XML, but not an `.elamx` document.
    NotAnElamxFile,
    /// A required element or attribute is missing.
    Missing { context: String, what: String },
    /// An element's text is not a number.
    NotANumber { context: String, text: String },
    /// A count, an index or a code that is a number but not a whole one.
    NotAWholeNumber { context: String, text: String },
    /// A value of an input that nothing can be calculated with.
    NotAllowed { context: String, text: String },
    /// Elements nested deeper than any eLamX file nests them.
    TooDeep { limit: usize },
    /// A criterion / D-matrix class name or edge-condition index the format
    /// defines but this crate does not know.
    Unknown { context: String, value: String },
    /// A layer references a material that the file does not define.
    UnknownMaterial { layer: String, material: String },
    /// The file is of a format after [`super::version::NEWEST`]. Reading what is
    /// known of it would show wrong results, so nothing is read.
    NewerVersion { version: String },
    /// Two different materials, fibres or matrices of the same id: whatever
    /// refers to it could mean either.
    DuplicateId { kind: &'static str, id: String },
    /// A micromechanic material whose model has no value for its inputs.
    NotCalculable { material: String, property: String },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Xml(e) => write!(f, "kein gültiges XML: {e}"),
            ReadError::NotAnElamxFile => write!(f, "kein <elamx>-Wurzelelement"),
            ReadError::Missing { context, what } => write!(f, "{context}: <{what}> fehlt"),
            ReadError::NotANumber { context, text } => {
                write!(f, "{context}: '{text}' ist keine Zahl")
            }
            ReadError::NotAWholeNumber { context, text } => {
                write!(f, "{context}: '{text}' ist keine ganze Zahl")
            }
            ReadError::NotAllowed { context, text } => {
                write!(f, "{context}: der Wert '{text}' ist nicht zulässig")
            }
            ReadError::TooDeep { limit } => {
                write!(f, "die Elemente sind tiefer als {limit} Ebenen verschachtelt")
            }
            ReadError::Unknown { context, value } => {
                write!(f, "{context}: '{value}' ist unbekannt")
            }
            ReadError::UnknownMaterial { layer, material } => write!(
                f,
                "Lage '{layer}' verweist auf das nicht vorhandene Material '{material}'"
            ),
            ReadError::NewerVersion { version } => {
                write!(f, "das Dateiformat {version} ist neuer als dieses Programm")
            }
            ReadError::DuplicateId { kind, id } => {
                write!(f, "{kind}: die Kennung '{id}' ist zweimal mit verschiedenen Werten vergeben")
            }
            ReadError::NotCalculable { material, property } => write!(
                f,
                "Material '{material}': {property} lässt sich aus Faser und Matrix nicht berechnen"
            ),
        }
    }
}

impl std::error::Error for ReadError {}

pub(super) type Result<T> = std::result::Result<T, ReadError>;

/// How deep an element may sit. eLamX's own files reach about eight levels
/// (`<elamx>`, `<laminates>`, `<laminat>`, a module element, its constraint,
/// ...); the limit leaves room for foreign modules carried through and
/// refuses the kind of document that exists only to be deep.
pub const MAX_DEPTH: usize = 64;

/// Parses XML the way both readers need it: refused, not crashed on, when it
/// nests deeper than [`MAX_DEPTH`].
///
/// The parser descends one call per level, and so does the pass-through of
/// unknown elements, so a document of ten thousand nested empty elements -
/// forty kilobytes - overflows the stack. A stack overflow is not an error
/// anything can catch: in the browser it kills the calculation worker, on the
/// desktop the whole process. Hence a count before the parse, over the raw
/// text, which needs no recursion and no well-formedness - whatever is not
/// well-formed the parser still reports as such.
pub(super) fn parse_document(xml: &str) -> Result<Document<'_>> {
    if nesting_exceeds(xml, MAX_DEPTH) {
        return Err(ReadError::TooDeep { limit: MAX_DEPTH });
    }
    Document::parse(xml).map_err(|e| ReadError::Xml(e.to_string()))
}

/// Whether any element in `xml` sits deeper than `limit`.
///
/// Comments, CDATA, processing instructions and declarations are skipped
/// whole, since they may contain `<` of their own; a start tag is read to its
/// `>` with quoted attribute values honoured, since they may contain `>`.
fn nesting_exceeds(xml: &str, limit: usize) -> bool {
    let bytes = xml.as_bytes();
    let skip_to = |from: usize, end: &[u8]| {
        bytes
            .get(from..)
            .and_then(|tail| tail.windows(end.len()).position(|w| w == end))
            .map_or(bytes.len(), |p| from + p + end.len())
    };
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &bytes[i..];
        if rest.starts_with(b"<!--") {
            i = skip_to(i + 4, b"-->");
        } else if rest.starts_with(b"<![CDATA[") {
            i = skip_to(i + 9, b"]]>");
        } else if rest.starts_with(b"<?") {
            i = skip_to(i + 2, b"?>");
        } else if rest.starts_with(b"<!") {
            i = skip_to(i + 2, b">");
        } else if rest.starts_with(b"</") {
            depth = depth.saturating_sub(1);
            i = skip_to(i + 2, b">");
        } else {
            let mut j = i + 1;
            let mut quote = None;
            while j < bytes.len() {
                let c = bytes[j];
                match quote {
                    Some(q) if c == q => quote = None,
                    Some(_) => {}
                    None if c == b'"' || c == b'\'' => quote = Some(c),
                    None if c == b'>' => break,
                    None => {}
                }
                j += 1;
            }
            if bytes[j - 1] != b'/' {
                depth += 1;
                if depth > limit {
                    return true;
                }
            }
            i = j + 1;
        }
    }
    false
}

/// A number the format uses as a count, an index or a code.
///
/// Read as a float, because that is what eLamX's writers put there for some
/// of them, and then held to being whole: `as usize` would make -1 an index
/// of 0 and 2.7 a term count of 2 without a word.
pub(super) fn whole_number(value: f64, context: &str, text: &str) -> Result<i64> {
    // 2^53: beyond it a float no longer tells whole numbers apart.
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0 {
        Ok(value as i64)
    } else {
        Err(ReadError::NotAWholeNumber {
            context: context.to_string(),
            text: text.to_string(),
        })
    }
}

/// A whole, non-negative number from an element's text.
pub(super) fn count(node: Node, tag: &str, context: &str) -> Result<usize> {
    let value = number(node, tag, context)?;
    let context = format!("{context}, <{tag}>");
    let raw = text(node, tag).unwrap_or_default();
    let whole = whole_number(value, &context, &raw)?;
    usize::try_from(whole).map_err(|_| ReadError::NotAWholeNumber {
        context,
        text: raw.to_string(),
    })
}

/// Parses an `.elamx` document.
pub fn read_elamx(xml: &str) -> Result<Project> {
    let doc = parse_document(xml)?;
    let root = doc.root_element();
    if root.tag_name().name() != "elamx" {
        return Err(ReadError::NotAnElamxFile);
    }

    let version = super::version::read(root)?;

    let mut import_notices = Vec::new();

    let mut materials = distinct(
        "Material",
        read_all(root, "materials", "material", read_material)?,
        |m: &mut Material| &mut m.id,
    )?;
    complete_parameters(&mut materials, &mut import_notices);
    let fibres = distinct(
        "Fasermaterial",
        read_all(root, "fibres", "fibre", read_fibre)?,
        |f: &mut Fibre| &mut f.id,
    )?;
    let matrices = distinct(
        "Matrixmaterial",
        read_all(root, "matrices", "matrix", read_matrix)?,
        |m: &mut MatrixMaterial| &mut m.id,
    )?;

    // Before the laminates, which resolve their layers against these: a
    // micromechanic material's stored properties are a cache eLamX itself
    // recomputes on every read of them, so they are recomputed here too.
    micromechanics::resolve(&mut materials, &fibres, &matrices).map_err(|error| match error {
        MicroError::Missing { material, kind, id } => ReadError::Unknown {
            context: format!("Material '{material}', {kind}"),
            value: id,
        },
        MicroError::NotCalculable { material, property } => {
            ReadError::NotCalculable { material, property: property.to_string() }
        }
    })?;

    let material_ids: HashSet<&str> = materials.iter().map(|m| m.id.as_str()).collect();
    let mut laminates =
        read_all(root, "laminates", "laminate", |n| read_laminate(n, &material_ids))?;
    let mut laminate_ids = HashSet::new();
    for entry in &mut laminates {
        let laminate = &mut entry.laminate;
        if laminate.id.trim().is_empty() {
            laminate.id = Uuid::new_v4().to_string();
        } else if laminate_ids.contains(&laminate.id) {
            // Everything that names a laminate finds the first; the second
            // is kept under an id of its own.
            import_notices.push(ImportNotice::DuplicateLaminateId {
                laminate: laminate.name.clone(),
            });
            laminate.id = Uuid::new_v4().to_string();
        }
        laminate_ids.insert(laminate.id.clone());
    }

    // Sections that belong to the project rather than to a laminate and that
    // this crate does not model. They travel as raw XML: dropping them would
    // delete real work on the next save.
    let mut unsupported_sections: Vec<RawElement> = root
        .children()
        .filter(|n| n.is_element())
        .filter(|n| {
            !super::unknown::SECTIONS.contains(&n.tag_name().name())
        })
        .map(raw)
        .collect();

    let mut unsupported_sandwiches = Vec::new();
    let sandwiches = super::sandwich::read(root, &mut unsupported_sandwiches, &mut import_notices);
    let mut web_extension = None;
    if let Some(node) = child(root, WEB_EXTENSION_TAG) {
        match read_web_extension(node) {
            Ok(extension) => web_extension = Some(extension),
            // Not an error for the file: everything eLamX itself stores was
            // read. What this build cannot interpret stays as it is - it may
            // be a newer version's data - and the user is told.
            Err(notice) => {
                import_notices.push(notice);
                unsupported_sections.push(raw(node));
            }
        }
    }

    // The extra criteria belong on the layers; the extension keeps no copy,
    // so there is one place they live while the project is open.
    if let Some(extension) = web_extension.as_mut() {
        let entries = std::mem::take(&mut extension.layer_criteria);
        apply_layer_criteria(&mut laminates, entries, &mut import_notices);
    }

    // This program wrote the forces into the optimisation itself for a while;
    // those are read there.
    let mut optimizations = read_optimizations(root)?;
    if let Some(extension) = web_extension.as_mut() {
        let entries = std::mem::take(&mut extension.optimization_shear);
        apply_optimization_shear(&mut optimizations, entries, &mut import_notices);
    }

    let mut project = Project {
        version,
        materials,
        fibres,
        matrices,
        laminates,
        unsupported_sections,
        optimizations,
        coupon_tests: details::read_coupon_tests(root)?,
        sandwiches,
        unsupported_sandwiches,
        web_extension,
        ..Default::default()
    };
    super::unknown::attach(root, &mut project, &mut import_notices);
    project.import_notices = import_notices;
    Ok(project)
}

/// Gives every material the parameters its file does not have, at eLamX's
/// defaults: there each new material starts with them. One notice for all
/// materials that lack the same, naming the criteria rather than up to 29
/// single values.
fn complete_parameters(materials: &mut [Material], notices: &mut Vec<ImportNotice>) {
    for material in materials {
        let mut lacking: Vec<String> = Vec::new();
        for (key, value) in DEFAULT_ADDITIONAL_VALUES {
            if material.additional_values.contains_key(*key) {
                continue;
            }
            material.additional_values.insert(key.to_string(), *value);
            let criterion = key.split('.').next().unwrap_or_default();
            // No criterion reads those of Ansys' LaRC03.
            if naming::criterion_to_java(criterion).is_some() && !lacking.iter().any(|c| c == criterion) {
                lacking.push(criterion.to_string());
            }
        }
        if lacking.is_empty() {
            continue;
        }
        let same = notices.iter_mut().find_map(|notice| match notice {
            ImportNotice::MissingParameters { materials, criteria } if *criteria == lacking => Some(materials),
            _ => None,
        });
        match same {
            Some(names) => names.push(material.name.clone()),
            None => notices.push(ImportNotice::MissingParameters {
                materials: vec![material.name.clone()],
                criteria: lacking,
            }),
        }
    }
}

/// Every `<item>` of every `<section>`. eLamX collects them from the whole
/// document, so a second section of the same name counts there and here.
pub(super) fn read_all<T>(
    root: Node,
    section: &str,
    item: &str,
    mut read: impl FnMut(Node) -> Result<T>,
) -> Result<Vec<T>> {
    let mut all = Vec::new();
    for section in root.children().filter(|n| n.has_tag_name(section)) {
        for node in section.children().filter(|n| n.has_tag_name(item)) {
            all.push(read(node)?);
        }
    }
    Ok(all)
}

/// The entries with an id each: an exact repetition is dropped, two different
/// ones of the same id are an error, and one without an id - which nothing can
/// refer to - gets one.
fn distinct<T: PartialEq>(
    kind: &'static str,
    mut all: Vec<T>,
    id_of: impl Fn(&mut T) -> &mut String,
) -> Result<Vec<T>> {
    let mut seen: HashMap<String, usize> = HashMap::with_capacity(all.len());
    let mut kept: Vec<T> = Vec::with_capacity(all.len());
    for mut entry in all.drain(..) {
        if id_of(&mut entry).trim().is_empty() {
            *id_of(&mut entry) = Uuid::new_v4().to_string();
        }
        let id = id_of(&mut entry).clone();
        match seen.get(&id) {
            Some(&first) if kept[first] == entry => {}
            Some(_) => return Err(ReadError::DuplicateId { kind, id }),
            None => {
                seen.insert(id, kept.len());
                kept.push(entry);
            }
        }
    }
    Ok(kept)
}

/// Reads `<webExtension>`, or says why it cannot.
fn read_web_extension(node: Node) -> std::result::Result<WebExtension, ImportNotice> {
    let schema = attr(node, "schema").unwrap_or_default();
    if schema.trim().parse::<u32>().ok() != Some(WEB_EXTENSION_SCHEMA) {
        return Err(ImportNotice::UnknownWebExtensionSchema {
            schema: schema.to_string(),
        });
    }
    // All text below the element rather than `node.text()`: a writer that
    // splits the CDATA section around a `]]>` - this one does - or that turns
    // it into escaped text leaves more than one text node behind.
    let json: String = node
        .descendants()
        .filter(|n| n.is_text())
        .filter_map(|n| n.text())
        .collect();
    let mut extension: WebExtension =
        serde_json::from_str(&json).map_err(|e| ImportNotice::InvalidWebExtension {
            message: e.to_string(),
        })?;
    // The attribute decides, not the copy inside the JSON: it is what was
    // checked above.
    extension.schema = WEB_EXTENSION_SCHEMA;
    Ok(extension)
}

// ---------------------------------------------------------------------------
// Materials
// ---------------------------------------------------------------------------

fn read_fibre(node: Node) -> Result<Fibre> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("Fasermaterial '{name}'");
    Ok(Fibre {
        id: attr(node, "uuid").unwrap_or_default().to_string(),
        name,
        e_par: number(node, "Epar", &ctx)?,
        e_nor: number(node, "Enor", &ctx)?,
        nue12: number(node, "nue12", &ctx)?,
        g: number(node, "G", &ctx)?,
        // The Java reader defaults these two to zero when the tag is missing,
        // which is how a file written before they existed still opens.
        g13: optional_number(node, "G13", &ctx)?.unwrap_or(0.0),
        g23: optional_number(node, "G23", &ctx)?.unwrap_or(0.0),
        rho: number(node, "rho", &ctx)?,
        alpha_t_par: number(node, "alphaTPar", &ctx)?,
        alpha_t_nor: number(node, "alphaTNor", &ctx)?,
        beta_par: number(node, "betaPar", &ctx)?,
        beta_nor: number(node, "betaNor", &ctx)?,
    })
}

fn read_matrix(node: Node) -> Result<MatrixMaterial> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("Matrixmaterial '{name}'");
    // No <G>: the Java class derives it from E and nue and refuses to be told
    // otherwise, so the file has never carried one.
    Ok(MatrixMaterial {
        id: attr(node, "uuid").unwrap_or_default().to_string(),
        name,
        e: number(node, "E", &ctx)?,
        nue: number(node, "nue", &ctx)?,
        rho: number(node, "rho", &ctx)?,
        alpha: number(node, "alpha", &ctx)?,
        beta: number(node, "beta", &ctx)?,
    })
}

/// The micromechanic half of a `<material>`, or `None` for a plain one.
///
/// Told apart by the `class` attribute, as the original does - the two kinds
/// live in the same `<materials>` list and share most of their tags.
fn read_micro_mechanics(node: Node, ctx: &str) -> Result<Option<MicroMechanics>> {
    if attr(node, "class") != Some(naming::MICRO_MATERIAL) {
        return Ok(None);
    }

    let id = |tag: &str| -> Result<String> {
        text(node, tag)
            .map(Cow::into_owned)
            .ok_or_else(|| ReadError::Missing {
                context: ctx.to_string(),
                what: tag.to_string(),
            })
    };

    let model = |tag: &str| -> Result<Model> {
        match text(node, tag) {
            Some(java) => naming::micro_model_from_java(&java).ok_or_else(|| ReadError::Unknown {
                context: format!("{ctx}, <{tag}>"),
                value: java.to_string(),
            }),
            // What eLamX substitutes for a missing or unresolvable model.
            None => Ok(Model::RuleOfMixture),
        }
    };

    Ok(Some(MicroMechanics {
        fibre_id: id("fibre")?,
        matrix_id: id("matrix")?,
        phi: number(node, "phi", ctx)?,
        // Since eLamX 3.3; before that the choice did not survive a save.
        rho_model: model("Rho_micromechmodel")?,
        e_par_model: model("Epar_micromechmodel")?,
        e_nor_model: model("Enor_micromechmodel")?,
        nue12_model: model("Nue12_micromechmodel")?,
        g_model: model("G_micromechmodel")?,
    }))
}

fn read_material(node: Node) -> Result<Material> {
    let id = attr(node, "uuid").unwrap_or_default().to_string();
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("Material '{name}'");

    let mut material = Material::new(
        id,
        name,
        number(node, "Epar", &ctx)?,
        number(node, "Enor", &ctx)?,
        number(node, "nue12", &ctx)?,
        number(node, "G", &ctx)?,
        optional_number(node, "rho", &ctx)?.unwrap_or(0.0),
    );

    material.g13 = optional_number(node, "G13", &ctx)?.unwrap_or(0.0);
    material.g23 = optional_number(node, "G23", &ctx)?.unwrap_or(0.0);
    material.alpha_t_par = optional_number(node, "alphaTPar", &ctx)?.unwrap_or(0.0);
    material.alpha_t_nor = optional_number(node, "alphaTNor", &ctx)?.unwrap_or(0.0);
    material.beta_par = optional_number(node, "betaPar", &ctx)?.unwrap_or(0.0);
    material.beta_nor = optional_number(node, "betaNor", &ctx)?.unwrap_or(0.0);
    material.r_par_ten = optional_number(node, "RParTen", &ctx)?.unwrap_or(0.0);
    material.set_r_par_com(optional_number(node, "RParCom", &ctx)?.unwrap_or(0.0));
    material.r_nor_ten = optional_number(node, "RNorTen", &ctx)?.unwrap_or(0.0);
    material.set_r_nor_com(optional_number(node, "RNorCom", &ctx)?.unwrap_or(0.0));
    material.set_r_shear(optional_number(node, "RShear", &ctx)?.unwrap_or(0.0));
    material.micro = read_micro_mechanics(node, &ctx)?;

    // Everything else is an additional value or a note. Parameters the ported
    // criteria read are translated to this crate's keys; other numbers keep
    // their Java name, and words - where the ply comes from, on what basis its
    // values stand - become notes, so that writing the file back drops
    // neither. The tags `MaterialDataBase.getMaterialsFromFile` reads out of a
    // catalogue file are notes even where they look like a number.
    const FIXED: [&str; 16] = [
        "Epar", "Enor", "nue12", "G", "G13", "G23", "rho", "alphaTPar", "alphaTNor", "betaPar",
        "betaNor", "RParTen", "RParCom", "RNorTen", "RNorCom", "RShear",
    ];
    const MICRO: [&str; 8] = [
        "fibre", "matrix", "phi", "Epar_micromechmodel", "Enor_micromechmodel",
        "Nue12_micromechmodel", "G_micromechmodel", "Rho_micromechmodel",
    ];
    const DESCRIPTION: [&str; 8] = [
        "fibreName", "fibreType", "matrixName", "matrixType", "type", "source", "basis",
        "condition",
    ];
    let mut seen = HashSet::new();
    for extra in node.children().filter(|n| n.is_element()) {
        let tag = extra.tag_name().name();
        // The first of two counts, as for every other field. What is passed
        // over here is kept by `unknown`.
        if FIXED.contains(&tag)
            || extra.tag_name().namespace() != node.tag_name().namespace()
            || (material.micro.is_some() && MICRO.contains(&tag))
        {
            continue;
        }
        let Some(text) = own_text(extra) else { continue };
        if !seen.insert(tag) {
            continue;
        }
        let known = naming::additional_value_from_java(tag);
        let value = if DESCRIPTION.contains(&tag) || MICRO.contains(&tag) {
            None
        } else {
            // A number this crate has no use for is only one if writing it
            // gives the same text back: a revision 007 is not 7.0.
            finite(&text).filter(|v| known.is_some() || crate::export::java_double(*v) == text)
        };
        match (value, known) {
            // Something with a structure of its own, which a note is not.
            (None, None)
                if !DESCRIPTION.contains(&tag) && extra.children().any(|n| n.is_element()) => {}
            (Some(value), _) => {
                material.additional_values.insert(known.unwrap_or(tag).to_string(), value);
            }
            (None, Some(_)) => {
                return Err(ReadError::NotANumber {
                    context: format!("{ctx}, Zusatzwert <{tag}>"),
                    text: text.into_owned(),
                });
            }
            (None, None) => {
                material.notes.insert(tag.to_string(), text.into_owned());
            }
        }
    }

    material.origins = details::read_origins(node, &material);
    Ok(material)
}

// ---------------------------------------------------------------------------
// Laminates
// ---------------------------------------------------------------------------

fn read_laminate(node: Node, materials: &HashSet<&str>) -> Result<ProjectLaminate> {
    let id = attr(node, "uuid").unwrap_or_default().to_string();
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("Laminat '{name}'");

    let mut laminate = Laminate::new(id, name.clone());
    laminate.symmetric = flag(node, "symmetric");
    laminate.with_middle_layer = flag(node, "with_middle_layer");
    laminate.invert_z = flag(node, "invert_z");
    laminate.offset = match attr(node, "offset") {
        Some(text) if !text.trim().is_empty() => {
            finite(text.trim()).ok_or_else(|| ReadError::NotANumber {
                context: format!("{ctx}, offset"),
                text: text.to_string(),
            })?
        }
        _ => 0.0,
    };

    let mut calculations = Vec::new();
    let mut bucklings = Vec::new();
    let mut last_ply_failures = Vec::new();
    let mut pressure_vessels = Vec::new();
    let mut deformations = Vec::new();
    let mut vibrations = Vec::new();
    let mut spring_ins = Vec::new();
    let mut cutouts = Vec::new();
    let mut bolted_joints = Vec::new();
    let mut bonded_joints = Vec::new();
    let mut profiles = Vec::new();
    let mut unsupported_modules = Vec::new();

    for element in node.children().filter(|n| n.is_element()) {
        match element.tag_name().name() {
            "layer" => laminate.layers.push(read_layer(element, materials, &ctx)?),
            "calculation" => calculations.push(read_calculation(element, &ctx)?),
            "buckling" => bucklings.push(read_buckling(element, &ctx)?),
            "lastplyfailure" => last_ply_failures.push(read_last_ply_failure(element, &ctx)?),
            "pressurevessel" | "tube" => pressure_vessels.push(read_pressure_vessel(element, &ctx)?),
            "deformation" => deformations.push(read_deformation(element, &ctx)?),
            "vibration" => vibrations.push(read_vibration(element, &ctx)?),
            "springIn" => spring_ins.push(read_spring_in(element, &ctx)?),
            "cutout" => cutouts.push(read_cutout(element, &ctx)?),
            "boltedjoint" => bolted_joints.push(details::read_bolted_joint(element, &ctx)?),
            "bondedjoint" => bonded_joints.push(details::read_bonded_joint(element, &ctx)?),
            "profile" => profiles.push(details::read_profile(element, &ctx)?),
            _ => unsupported_modules.push(raw(element)),
        }
    }

    // A layer's id only tells it from the others of its stack. The first of
    // two keeps it, because that is the one the web extension finds.
    let mut layer_ids = HashSet::new();
    for layer in &mut laminate.layers {
        if layer.id.trim().is_empty() || layer_ids.contains(&layer.id) {
            layer.id = Uuid::new_v4().to_string();
        }
        layer_ids.insert(layer.id.clone());
    }

    Ok(ProjectLaminate {
        laminate,
        calculations,
        bucklings,
        last_ply_failures,
        pressure_vessels,
        deformations,
        vibrations,
        spring_ins,
        cutouts,
        bolted_joints,
        bonded_joints,
        profiles,
        unsupported_modules,
    })
}

fn read_layer(node: Node, materials: &HashSet<&str>, parent: &str) -> Result<Layer> {
    let id = attr(node, "uuid").unwrap_or_default().to_string();
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Lage '{name}'");

    let material_id = text(node, "material")
        .ok_or_else(|| ReadError::Missing {
            context: ctx.clone(),
            what: "material".into(),
        })?
        .into_owned();
    if !materials.contains(material_id.as_str()) {
        return Err(ReadError::UnknownMaterial {
            layer: name,
            material: material_id,
        });
    }

    let mut layer = Layer::new(
        id,
        name,
        material_id,
        number(node, "angle", &ctx)?,
        number(node, "thickness", &ctx)?,
    );

    // Absent means "the original's default", which is Puck (DataLayer's
    // constructor). An unknown name is an error rather than that default.
    layer.criterion_id = Some(match text(node, "criterion") {
        None => crate::failure::PUCK_ID.to_string(),
        Some(java) => criterion(&java, &format!("{ctx}, Versagenskriterium"))?,
    });
    layer.criterion_level = criterion_level(text(node, "criterion_level").as_deref(), &ctx)?;
    // The further ones come from the web extension.
    if let Some(java) = text(node, "criterion2") {
        layer.extra_criteria = vec![criterion(&java, &format!("{ctx}, zweites Versagenskriterium"))?];
        let level = criterion_level(child(node, "criterion2").and_then(|n| attr(n, "level")), &ctx)?;
        if level != 1.0 {
            layer.extra_levels = vec![level];
        }
    }

    Ok(layer)
}

pub(super) fn criterion(java: &str, context: &str) -> Result<String> {
    let id = naming::criterion_from_java(java);
    id.map(str::to_string).ok_or_else(|| ReadError::Unknown { context: context.to_string(), value: java.to_string() })
}

/// The load level of a criterion, 1 if none is given. eLamX refuses the same.
pub(super) fn criterion_level(value: Option<&str>, context: &str) -> Result<f64> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(1.0) };
    finite(value).filter(|level| crate::model::is_level(*level)).ok_or_else(|| ReadError::NotAllowed {
        context: format!("{context}, Lastniveau"),
        text: value.to_string(),
    })
}

/// The load tags a `<calculation>` carries.
///
/// Its own function because the optimisation's CLT constraint carries exactly
/// the same set - the Java writes both with one `storeInput`, so this reads
/// both with one reader.
fn read_loads(node: Node, ctx: &str) -> Result<Loads> {
    Ok(Loads {
        n_x: number(node, "n_x", ctx)?,
        n_y: number(node, "n_y", ctx)?,
        n_xy: number(node, "n_xy", ctx)?,
        m_x: number(node, "m_x", ctx)?,
        m_y: number(node, "m_y", ctx)?,
        m_xy: number(node, "m_xy", ctx)?,
        delta_t: number(node, "deltat", ctx)?,
        delta_h: number(node, "deltah", ctx)?,
        ..Default::default()
    })
}

fn read_use_strain(node: Node) -> [bool; 6] {
    std::array::from_fn(|i| boolean(node, &format!("useStrain{i}")))
}

fn read_transverse(node: Node, ctx: &str) -> Result<TransverseForces> {
    Ok(TransverseForces {
        q_x: optional_number(node, "q_x", ctx)?.unwrap_or(0.0),
        q_y: optional_number(node, "q_y", ctx)?.unwrap_or(0.0),
    })
}

fn read_calculation(node: Node, parent: &str) -> Result<NamedCalculation> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Berechnung '{name}'");

    Ok(NamedCalculation {
        loads: read_loads(node, &ctx)?,
        strains: Strains {
            epsilon_x: number(node, "epsilon_x", &ctx)?,
            epsilon_y: number(node, "epsilon_y", &ctx)?,
            gamma_xy: number(node, "gamma_xy", &ctx)?,
            kappa_x: number(node, "kappa_x", &ctx)?,
            kappa_y: number(node, "kappa_y", &ctx)?,
            kappa_xy: number(node, "kappa_xy", &ctx)?,
        },
        use_strain: read_use_strain(node),
        keep_hygrothermal_constant: boolean(node, "keepHygrothermalConstant"),
        transverse: read_transverse(node, &ctx)?,
        name,
        unknown: Default::default(),
    })
}

/// The functions of a plate analysis. A file that names none comes from a
/// version that only had the beam's.
fn ansatz(node: Node, ctx: &str) -> Result<Ansatz> {
    match text(node, "ansatz") {
        None => Ok(Ansatz::Beam),
        Some(java) => naming::ansatz_from_java(&java).ok_or_else(|| ReadError::Unknown {
            context: format!("{ctx}, <ansatz>"),
            value: java.into_owned(),
        }),
    }
}

/// The tags a `<buckling>` carries, shared with the optimisation constraint.
fn read_buckling_input(node: Node, ctx: &str) -> Result<BucklingInput> {
    Ok(BucklingInput {
        length: number(node, "length", ctx)?,
        width: number(node, "width", ctx)?,
        n_x: number(node, "n_x", ctx)?,
        n_y: number(node, "n_y", ctx)?,
        n_xy: number(node, "n_xy", ctx)?,
        bc_x: boundary(node, "bcx", ctx)?,
        bc_y: boundary(node, "bcy", ctx)?,
        m: count(node, "m", ctx)?,
        n: count(node, "n", ctx)?,
        d_matrix: d_matrix(node, ctx)?,
        stiffeners: read_stiffeners(node, ctx)?,
        ansatz: ansatz(node, ctx)?,
        stiffeners_carry_load: boolean(node, "stiffenerLoad"),
    })
}

fn read_buckling(node: Node, parent: &str) -> Result<NamedBuckling> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Beulanalyse '{name}'");
    let input = read_buckling_input(node, &ctx)?;
    Ok(NamedBuckling { name, input, unknown: Default::default() })
}

fn read_last_ply_failure(node: Node, parent: &str) -> Result<NamedLastPlyFailure> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Last-Ply-Failure-Analyse '{name}'");

    let input = LastPlyFailureInput {
        loads: Loads {
            n_x: number(node, "n_x", &ctx)?,
            n_y: number(node, "n_y", &ctx)?,
            n_xy: number(node, "n_xy", &ctx)?,
            m_x: number(node, "m_x", &ctx)?,
            m_y: number(node, "m_y", &ctx)?,
            m_xy: number(node, "m_xy", &ctx)?,
            // Written since eLamX 3.3, and only when they are not zero.
            delta_t: optional_number(node, "deltat", &ctx)?.unwrap_or(0.0),
            delta_h: optional_number(node, "deltah", &ctx)?.unwrap_or(0.0),
            ..Default::default()
        },
        degradation_factor: number(node, "degradationFactor", &ctx)?,
        epsilon_crit: number(node, "epsilon_crit", &ctx)?,
        j_a: number(node, "j_a", &ctx)?,
        // The Java reader passes this through Boolean.parseBoolean, where
        // anything but "true" means false - including a missing element.
        degrade_all_on_fibre_failure: boolean(node, "degradeAllOnFibreFailure"),
        keep_hygrothermal_constant: boolean(node, "keepHygrothermalConstant"),
    };

    Ok(NamedLastPlyFailure { name, input, unknown: Default::default() })
}

/// The tags a `<deformation>` carries, shared with the optimisation
/// constraint.
fn read_deformation_input(node: Node, ctx: &str) -> Result<DeformationInput> {
    let mut loads = Vec::new();
    for element in node.children().filter(|n| n.is_element()) {
        match element.tag_name().name() {
            "pointload" => {
                let load_name = attr(element, "name").unwrap_or_default().to_string();
                let lctx = format!("{ctx}, Einzellast '{load_name}'");
                loads.push(NamedLoad::point(
                    load_name,
                    number(element, "xposition", &lctx)?,
                    number(element, "yposition", &lctx)?,
                    number(element, "force", &lctx)?,
                ));
            }
            "surfaceLoad_const_full" => {
                let load_name = attr(element, "name").unwrap_or_default().to_string();
                let lctx = format!("{ctx}, Flächenlast '{load_name}'");
                loads.push(NamedLoad::surface(load_name, number(element, "force", &lctx)?));
            }
            _ => {}
        }
    }

    Ok(DeformationInput {
        length: number(node, "length", ctx)?,
        width: number(node, "width", ctx)?,
        bc_x: boundary(node, "bcx", ctx)?,
        bc_y: boundary(node, "bcy", ctx)?,
        m: count(node, "m", ctx)?,
        n: count(node, "n", ctx)?,
        d_matrix: d_matrix(node, ctx)?,
        loads,
        stiffeners: read_stiffeners(node, ctx)?,
        ansatz: ansatz(node, ctx)?,
        // Absent in a file written before the field existed, and eLamX itself
        // defaults it to zero rather than refusing.
        max_displacement_z: optional_number(node, "maxDisplacement", ctx)?.unwrap_or(0.0),
    })
}

fn read_deformation(node: Node, parent: &str) -> Result<NamedDeformation> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Plattenverformung '{name}'");
    let input = read_deformation_input(node, &ctx)?;
    Ok(NamedDeformation { name, input, unknown: Default::default() })
}

/// An edge condition, stored as the index into eLamX's own array.
fn boundary(node: Node, tag: &str, ctx: &str) -> Result<crate::plate::BoundaryCondition> {
    let index = count(node, tag, ctx)?;
    naming::boundary_from_index(index).ok_or_else(|| ReadError::Unknown {
        context: format!("{ctx}, <{tag}>"),
        value: index.to_string(),
    })
}

/// The bending-stiffness idealisation, by Java class name.
///
/// A missing `<dmatrixservice>` means a file written before the choice
/// existed; those carry `<wholed>` instead, which the original maps to the
/// standard or the special-orthotropic matrix. All three plate analyses store
/// it the same way, so they read it the same way.
fn d_matrix(node: Node, ctx: &str) -> Result<crate::plate::DMatrixKind> {
    match text(node, "dmatrixservice") {
        Some(java) => naming::d_matrix_from_java(&java).ok_or_else(|| ReadError::Unknown {
            context: format!("{ctx}, Biegesteifigkeit"),
            value: java.to_string(),
        }),
        None => Ok(match text(node, "wholed").as_deref() {
            Some("false") => crate::plate::DMatrixKind::SpecialOrthotropic,
            _ => crate::plate::DMatrixKind::Standard,
        }),
    }
}

fn read_vibration(node: Node, parent: &str) -> Result<NamedVibration> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Schwingungsanalyse '{name}'");

    Ok(NamedVibration {
        name,
        unknown: Default::default(),
        input: VibrationInput {
            length: number(node, "length", &ctx)?,
            width: number(node, "width", &ctx)?,
            bc_x: boundary(node, "bcx", &ctx)?,
            bc_y: boundary(node, "bcy", &ctx)?,
            m: count(node, "m", &ctx)?,
            n: count(node, "n", &ctx)?,
            d_matrix: d_matrix(node, &ctx)?,
            stiffeners: read_stiffeners(node, &ctx)?,
            ansatz: ansatz(node, &ctx)?,
        },
    })
}

fn read_spring_in(node: Node, parent: &str) -> Result<NamedSpringIn> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Spring-In '{name}'");

    // The model sits in a child element that names its Java class, with its
    // own numeric properties under it - the same reflected shape the stiffener
    // profiles use, and written by the same kind of code.
    let model_node = child(node, "SpringInModel").ok_or_else(|| ReadError::Missing {
        context: ctx.clone(),
        what: "SpringInModel".to_string(),
    })?;
    let class = attr(model_node, "classname").ok_or_else(|| ReadError::Missing {
        context: ctx.clone(),
        what: "classname".to_string(),
    })?;
    let code = naming::spring_in_model_from_java(class).ok_or_else(|| ReadError::Unknown {
        context: format!("{ctx}, Modell"),
        value: class.to_string(),
    })?;
    let model = match code {
        "simple_radford" => SpringInModel::SimpleRadford,
        // On the crossed names see spring_in::SpringInModel::chemical_term:
        // `eps_cu` is the one around the bend, whatever the property sheet
        // says.
        _ => SpringInModel::EnhancedRadford {
            eps_circumferential: number(model_node, "eps_cu", &ctx)?,
            eps_thickness: number(model_node, "eps_cr", &ctx)?,
        },
    };

    Ok(NamedSpringIn {
        name,
        unknown: Default::default(),
        input: SpringInInput {
            model,
            model_name: attr(model_node, "name")
                .unwrap_or(model.default_name())
                .to_string(),
            angle: number(node, "angle", &ctx)?,
            radius: number(node, "radius", &ctx)?,
            alphat_thick: number(node, "alphat_thick", &ctx)?,
            base_temp: number(node, "baseTemp", &ctx)?,
            hardening_temp: number(node, "hardeningTemp", &ctx)?,
            // Boolean.parseBoolean again: anything but "true" is false.
            use_auto_calc_alphat_thick: boolean(node, "useAutoCalcAlphat_thick"),
            zero_deg_as_circum_dir: boolean(node, "zeroDegAsCircumDir"),
            opening_moment: optional_number(node, "opening_moment", &ctx)?.unwrap_or(0.0),
        },
    })
}

fn read_cutout(node: Node, parent: &str) -> Result<NamedCutout> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Ausschnitt '{name}'");

    // The shape sits in a child element naming its Java class, with its own
    // properties under it - the third module to use that reflected shape,
    // after the stiffeners and the spring-in model.
    let shape_node = child(node, "CutoutGeometry").ok_or_else(|| ReadError::Missing {
        context: ctx.clone(),
        what: "CutoutGeometry".to_string(),
    })?;
    let class = attr(shape_node, "classname").ok_or_else(|| ReadError::Missing {
        context: ctx.clone(),
        what: "classname".to_string(),
    })?;
    let code = naming::cutout_shape_from_java(class).ok_or_else(|| ReadError::Unknown {
        context: format!("{ctx}, Form"),
        value: class.to_string(),
    })?;

    let a = number(shape_node, "A", &ctx)?;
    // `Terme` is the German property name, capital and all - it is what the
    // reflection wrote, so it is what the file says.
    let terms = |ctx: &str| -> Result<usize> { count(shape_node, "Terme", ctx) };
    let geometry = match code {
        "circular" => CutoutGeometry::Circular { a },
        "elliptical" => CutoutGeometry::Elliptical { a, b: number(shape_node, "B", &ctx)? },
        "square" => CutoutGeometry::Square { a, terms: terms(&ctx)? },
        _ => CutoutGeometry::Rectangular {
            a,
            b: number(shape_node, "B", &ctx)?,
            terms: terms(&ctx)?,
        },
    };

    Ok(NamedCutout {
        name,
        unknown: Default::default(),
        input: CutoutInput {
            geometry,
            n_x: number(node, "n_xx", &ctx)?,
            n_y: number(node, "n_yy", &ctx)?,
            n_xy: number(node, "n_xy", &ctx)?,
            m_x: number(node, "m_xx", &ctx)?,
            m_y: number(node, "m_yy", &ctx)?,
            m_xy: number(node, "m_xy", &ctx)?,
            values: count(node, "val", &ctx)?,
            notch: details::read_notch(node, &ctx)?,
        },
    })
}

/// `<optimizations>` - a project-level section, because a search is not about
/// a laminate; it is looking for one.
fn read_optimizations(root: Node) -> Result<Vec<NamedOptimization>> {
    read_all(root, "optimizations", "optimization", |node| {
        let name = attr(node, "name").unwrap_or_default().to_string();
        let ctx = format!("Optimierung '{name}'");

        let class = text(node, "optimizer").ok_or_else(|| ReadError::Missing {
            context: ctx.clone(),
            what: "optimizer".to_string(),
        })?;
        let optimizer = naming::optimizer_from_java(&class).ok_or_else(|| ReadError::Unknown {
            context: format!("{ctx}, Verfahren"),
            value: class.to_string(),
        })?;

        let criterion_java = text(node, "criterion").ok_or_else(|| ReadError::Missing {
            context: ctx.clone(),
            what: "criterion".to_string(),
        })?;
        let criterion_id =
            naming::criterion_from_java(&criterion_java).ok_or_else(|| ReadError::Unknown {
                context: format!("{ctx}, Kriterium"),
                value: criterion_java.to_string(),
            })?;

        // `<angles number="N">` with one `<angleK>` per entry, which is how
        // the reflected writer lays out a list it has no element name for.
        let angles_node = child(node, "angles").ok_or_else(|| ReadError::Missing {
            context: ctx.clone(),
            what: "angles".to_string(),
        })?;
        let count: usize = attr(angles_node, "number")
            .and_then(|v| v.trim().parse().ok())
            .ok_or_else(|| ReadError::Missing {
                context: ctx.clone(),
                what: "angles/number".to_string(),
            })?;
        // No `with_capacity(count)`: the count is the file's say-so, and a
        // file saying 10^14 would abort on the allocation before the missing
        // `<angle0>` could be reported. Each angle is an element in the file,
        // so the loop itself cannot outrun the input. Looked up in a map,
        // because searching the list for every one of its own entries is
        // quadratic.
        let mut by_tag: HashMap<&str, Node> = HashMap::new();
        for angle in angles_node.children().filter(|n| n.is_element()) {
            by_tag.entry(angle.tag_name().name()).or_insert(angle);
        }
        let mut angles = Vec::new();
        for i in 0..count {
            let tag = format!("angle{i}");
            let text = by_tag.get(tag.as_str()).copied().and_then(own_text);
            angles.push(parse_number(text, &tag, &ctx)?);
        }

        let mut constraints = Vec::new();
        for element in node
            .children()
            .filter(|n| n.has_tag_name("minimalReserverFactorCalculator"))
        {
            constraints.push(read_constraint(element, &ctx)?);
        }

        Ok(NamedOptimization {
            unknown: Default::default(),
            name,
            optimizer: optimizer.to_string(),
            angle_type: text(node, "angletype")
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0),
            input: OptimizationInput {
                angles,
                thickness: number(node, "thickness", &ctx)?,
                material_id: text(node, "material").unwrap_or_default().into_owned(),
                criterion_id: criterion_id.to_string(),
                constraints,
                symmetric: boolean(node, "symmetriclaminat"),
                ..Default::default()
            },
        })
    })
}

/// One `<minimalReserverFactorCalculator>` - the misspelling is the
/// original's, and the file format is what it is.
///
/// The body is the same tag set the matching module element carries, because
/// the Java writes it with the very same `storeInput` the module uses. So this
/// reads a `<buckling>` without its wrapper, and so on.
fn read_constraint(node: Node, parent: &str) -> Result<Constraint> {
    let class = attr(node, "classname").ok_or_else(|| ReadError::Missing {
        context: parent.to_string(),
        what: "classname".to_string(),
    })?;
    let kind = naming::constraint_from_java(class).ok_or_else(|| ReadError::Unknown {
        context: format!("{parent}, Anforderung"),
        value: class.to_string(),
    })?;
    let ctx = format!("{parent}, Anforderung '{kind}'");

    Ok(match kind {
        // This program wrote the loads alone up to 0.4.0, hence the defaults.
        "clt" => {
            let strain = |tag: &str| -> Result<f64> {
                Ok(optional_number(node, tag, &ctx)?.unwrap_or(0.0))
            };
            Constraint::Clt {
                loads: read_loads(node, &ctx)?,
                strains: Strains {
                    epsilon_x: strain("epsilon_x")?,
                    epsilon_y: strain("epsilon_y")?,
                    gamma_xy: strain("gamma_xy")?,
                    kappa_x: strain("kappa_x")?,
                    kappa_y: strain("kappa_y")?,
                    kappa_xy: strain("kappa_xy")?,
                },
                use_strain: read_use_strain(node),
                keep_hygrothermal_constant: boolean(node, "keepHygrothermalConstant"),
                transverse: read_transverse(node, &ctx)?,
            }
        }
        "buckling" => Constraint::Buckling { input: read_buckling_input(node, &ctx)? },
        "deformation" => Constraint::Deformation { input: read_deformation_input(node, &ctx)? },
        "tube" => Constraint::Tube { input: read_tube_input(node, &ctx)? },
        _ => Constraint::PressureVessel { input: read_pressure_vessel_input(node, &ctx)? },
    })
}

/// The `<Stiffener>` children of a buckling, deformation or vibration element.
///
/// The profile is identified by Java class name, and its geometry parameters
/// are written under their own property names - `LoadSaveStiffeners` derives
/// both from the service's `getPropertyDefinitions()` by reflection, so the tag
/// names ARE the Java field names, capital letters and all.
fn read_stiffeners(node: Node, parent: &str) -> Result<Vec<Stiffener>> {
    let mut stiffeners = Vec::new();
    for element in node.children().filter(|n| n.is_element()) {
        if element.tag_name().name() != "Stiffener" {
            continue;
        }
        let name = attr(element, "name").unwrap_or_default().to_string();
        let ctx = format!("{parent}, Versteifung '{name}'");

        let class = attr(element, "classname").ok_or_else(|| ReadError::Missing {
            context: ctx.clone(),
            what: "classname".to_string(),
        })?;
        let profile =
            naming::stiffener_profile_from_java(class).ok_or_else(|| ReadError::Unknown {
                context: format!("{ctx}, Profil"),
                value: class.to_string(),
            })?;

        let raw = number(element, "direction", &ctx)?;
        let index = i32::try_from(whole_number(raw, &ctx, &raw.to_string())?).unwrap_or(i32::MAX);
        let direction =
            StiffenerDirection::from_java_index(index).ok_or_else(|| ReadError::Unknown {
                context: format!("{ctx}, <direction>"),
                value: index.to_string(),
            })?;

        let v = |tag: &str| number(element, tag, &ctx);
        let geometry = match profile {
            // No <z>: the direct input does not list it among its properties,
            // so eLamX never writes one - see plate::stiffener on why nothing
            // misses it.
            "direct" => StiffenerGeometry::Direct {
                e: v("E")?,
                i: v("I")?,
                g: v("G")?,
                j: v("J")?,
                a: v("A")?,
                rho: v("Rho")?,
            },
            "i_profile" => StiffenerGeometry::IProfile {
                w1: v("w1")?,
                t1: v("t1")?,
                e: v("E")?,
                g: v("G")?,
                rho: v("Rho")?,
            },
            "t_profile" => StiffenerGeometry::TProfile {
                w1: v("w1")?,
                t1: v("t1")?,
                w2: v("w2")?,
                t2: v("t2")?,
                e: v("E")?,
                g: v("G")?,
                rho: v("Rho")?,
            },
            // Unreachable as the table stands: `stiffener_profile_from_java`
            // above only yields these three. It is an error rather than an
            // `unreachable!` because a `match` on a `&str` gets no
            // exhaustiveness check - adding a fourth profile to
            // naming::STIFFENER_PROFILES and forgetting this arm would
            // otherwise turn a file the reader accepts into a panic, and a
            // panic in the core takes the whole wasm module with it.
            other => {
                return Err(ReadError::Unknown {
                    context: format!("{ctx}, Profil"),
                    value: other.to_string(),
                });
            }
        };

        stiffeners.push(Stiffener {
            name,
            direction,
            position: number(element, "position", &ctx)?,
            geometry,
        });
    }
    Ok(stiffeners)
}

/// The tags a `<pressurevessel>` carries, shared with the optimisation
/// constraint.
fn read_pressure_vessel_input(node: Node, ctx: &str) -> Result<PressureVesselInput> {
    read_vessel(node, ctx, ["pressure", "radius", "radiustype"])
}

/// The tags of a `<tube>`. eLamX writes that for a vessel with further loads,
/// so that older versions do not show it without them.
fn read_tube_input(node: Node, ctx: &str) -> Result<PressureVesselInput> {
    let vessel = read_vessel(node, ctx, ["tube_pressure", "tube_radius", "tube_radiustype"])?;
    let length = optional_number(node, "length", ctx)?;
    if let Some(length) = length.filter(|length| *length <= 0.0) {
        return Err(ReadError::NotAllowed { context: format!("{ctx}, <length>"), text: length.to_string() });
    }
    Ok(PressureVesselInput {
        axial_force: optional_number(node, "axial_force", ctx)?.unwrap_or(0.0),
        bending_moment: optional_number(node, "bending_moment", ctx)?.unwrap_or(0.0),
        torque: optional_number(node, "torque", ctx)?.unwrap_or(0.0),
        length,
        end_caps: text(node, "end_caps").is_none() || boolean(node, "end_caps"),
        ..vessel
    })
}

fn read_vessel(node: Node, ctx: &str, [pressure, radius, radiustype]: [&str; 3]) -> Result<PressureVesselInput> {
    // The format stores the radius type as the Java constant's own value
    // (1/2/4), not as an index - see PressureVesselInput.
    let raw = number(node, radiustype, ctx)?;
    let radius_type = match whole_number(raw, ctx, &raw.to_string())? {
        1 => RadiusType::Inner,
        2 => RadiusType::Mean,
        4 => RadiusType::Outer,
        other => {
            return Err(ReadError::Unknown {
                context: format!("{ctx}, <{radiustype}>"),
                value: other.to_string(),
            })
        }
    };

    Ok(PressureVesselInput {
        pressure: number(node, pressure, ctx)?,
        radius: number(node, radius, ctx)?,
        radius_type,
        ..Default::default()
    })
}

fn read_pressure_vessel(node: Node, parent: &str) -> Result<NamedPressureVessel> {
    let name = attr(node, "name").unwrap_or_default().to_string();
    let ctx = format!("{parent}, Drucktank '{name}'");
    let tube = node.tag_name().name() == "tube";
    let input = if tube { read_tube_input(node, &ctx) } else { read_pressure_vessel_input(node, &ctx) }?;
    Ok(NamedPressureVessel { name, input, unknown: Default::default() })
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

pub(super) fn child<'a>(node: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|n| n.has_tag_name(tag))
}

pub(super) fn attr<'a>(node: Node<'a, 'a>, name: &str) -> Option<&'a str> {
    node.attribute(name)
}

/// `Boolean.parseBoolean`: anything but "true" is false.
fn flag(node: Node, name: &str) -> bool {
    node.attribute(name).is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
}

/// The same for an element; a missing one is false.
fn boolean(node: Node, tag: &str) -> bool {
    text(node, tag).is_some_and(|t| t.eq_ignore_ascii_case("true"))
}

/// The text of the first such child, `None` when it is missing or empty.
pub(super) fn text<'a>(node: Node<'a, 'a>, tag: &str) -> Option<Cow<'a, str>> {
    child(node, tag).and_then(own_text)
}

/// An element's own text. A comment in the middle of it leaves two pieces;
/// reading only the first would turn `1<!-- -->5` into 1.
pub(super) fn own_text<'a>(node: Node<'a, 'a>) -> Option<Cow<'a, str>> {
    let mut pieces = node.children().filter(|n| n.is_text()).filter_map(|n| n.text());
    let first = pieces.next()?;
    let text = match pieces.next() {
        None => Cow::Borrowed(first.trim()),
        Some(second) => {
            let mut all = format!("{first}{second}");
            pieces.for_each(|piece| all.push_str(piece));
            Cow::Owned(all.trim().to_string())
        }
    };
    (!text.is_empty()).then_some(text)
}

/// A finite number. `NaN`, `Infinity` and `1e999` are numbers to the parser
/// but not to any calculation here.
pub(super) fn finite(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_number(text: Option<Cow<str>>, tag: &str, context: &str) -> Result<f64> {
    let raw = text.ok_or_else(|| ReadError::Missing {
        context: context.to_string(),
        what: tag.to_string(),
    })?;
    finite(&raw).ok_or_else(|| ReadError::NotANumber {
        context: format!("{context}, <{tag}>"),
        text: raw.into_owned(),
    })
}

fn number(node: Node, tag: &str, context: &str) -> Result<f64> {
    parse_number(text(node, tag), tag, context)
}

pub(super) fn optional_number(node: Node, tag: &str, context: &str) -> Result<Option<f64>> {
    match text(node, tag) {
        None => Ok(None),
        some => parse_number(some, tag, context).map(Some),
    }
}

/// An element this crate does not interpret, exactly as it stands in the
/// file: comments, CDATA and white space included.
pub(super) fn raw(node: Node) -> RawElement {
    let mut xml = node.document().input_text()[node.range()].to_string();
    // A prefix declared further up means nothing once the element stands on
    // its own, so the declaration comes along.
    let own = &xml[..xml.find('>').map_or(xml.len(), |end| end + 1)];
    let mut declarations = String::new();
    for namespace in node.namespaces() {
        let attribute = match namespace.name() {
            Some("xml") => continue,
            Some(prefix) => format!("xmlns:{prefix}"),
            None => "xmlns".to_string(),
        };
        let declared = own.split_whitespace().any(|part| {
            part.strip_prefix(attribute.as_str()).is_some_and(|rest| rest.trim_start().starts_with('=') || rest.is_empty())
        });
        if !declared {
            declarations.push_str(&format!(
                " {attribute}=\"{}\"",
                super::write::escape(namespace.uri())
            ));
        }
    }
    if !declarations.is_empty() {
        let name_end = xml[1..]
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .map_or(xml.len(), |i| i + 1);
        xml.insert_str(name_end, &declarations);
    }
    RawElement { tag: node.tag_name().name().to_string(), xml }
}
