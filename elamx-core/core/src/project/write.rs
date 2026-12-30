//! [`Project`] -> `.elamx`.
//!
//! Hand-written rather than driven by a serialisation library: the element
//! order, the indentation and the number formatting all have to match what
//! eLamX 3.x itself writes, so that a file saved here is a small diff against
//! the same file saved there - not a reformatting of the whole document.

use super::{details, naming};
use super::unknown::{self, Unknown};
use super::web_extension::{
    collect_layer_criteria, collect_optimization_shear, to_cdata, WebExtension, WEB_EXTENSION_SCHEMA, WEB_EXTENSION_TAG,
};
use super::{
    NamedBuckling, NamedCalculation, NamedDeformation, NamedLastPlyFailure, NamedPressureVessel,
    NamedCutout, NamedOptimization, NamedSpringIn, NamedVibration, Project, ProjectLaminate,
};
use crate::clt::{Loads, PressureVesselInput, RadiusType, Strains};
use crate::export::java_double;
use crate::plate::{Ansatz, BucklingInput, DeformationInput, Stiffener, StiffenerGeometry, TransverseLoad};
use crate::micromechanics::{Fibre, MatrixMaterial};
use crate::model::{Laminate, Material};
use crate::cutout::CutoutGeometry;
use crate::optimization::Constraint;
use crate::detail::interlaminar::TransverseForces;
use crate::model::{R13, R23, R33T};
use crate::spring_in::SpringInModel;
use std::collections::BTreeMap;

/// Serialises a project to `.elamx` XML.
pub fn write_elamx(project: &Project) -> String {
    let mut out = String::with_capacity(8 * 1024);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let root = out.len();
    out.push_str("<elamx version=\"1\">\n");
    unknown::insert_attributes(&mut out, root, project.unknown.get("elamx"));

    // `<fibres>` and what follows only when there is something to write: an
    // empty one in a project that never had it would be a diff against the
    // desktop for nothing. The order is the one eLamX 3.x writes.
    section(project, "laminates", true, &mut out, |out| {
        for entry in &project.laminates {
            write_laminate(entry, &project.unknown, out);
        }
    });
    let with_id = |out: &mut String, start: usize, tag: &str, id: &str| {
        if !project.unknown.is_empty() {
            unknown::insert(out, start, project.unknown.get(&unknown::key(tag, id)));
        }
    };
    section(project, "materials", true, &mut out, |out| {
        for material in &project.materials {
            let start = out.len();
            write_material(material, out);
            with_id(out, start, "material", &material.id);
        }
    });
    section(project, "fibres", !project.fibres.is_empty(), &mut out, |out| {
        for fibre in &project.fibres {
            let start = out.len();
            write_fibre(fibre, out);
            with_id(out, start, "fibre", &fibre.id);
        }
    });
    section(project, "matrices", !project.matrices.is_empty(), &mut out, |out| {
        for matrix in &project.matrices {
            let start = out.len();
            write_matrix(matrix, out);
            with_id(out, start, "matrix", &matrix.id);
        }
    });
    // Only when there is something in it, so a project that uses no web-only
    // feature is written exactly as eLamX 3.x would write it. And not at all
    // when the file already carried one this build could not read: that is a
    // newer version's data, it travels below as it came, and a second element
    // beside it would leave the next reader to guess which one counts.
    let foreign_extension = project
        .unsupported_sections
        .iter()
        .any(|s| s.tag == WEB_EXTENSION_TAG);
    section(project, "optimizations", !project.optimizations.is_empty(), &mut out, |out| {
        for optimization in &project.optimizations {
            let start = out.len();
            write_optimization(optimization, foreign_extension, out);
            unknown::insert(out, start, Some(&optimization.unknown));
        }
    });

    section(project, "coupontests", !project.coupon_tests.is_empty(), &mut out, |out| {
        for test in &project.coupon_tests {
            let start = out.len();
            details::write_coupon_test(test, out);
            unknown::insert(out, start, Some(&test.unknown));
        }
    });

    let sandwiches = !project.sandwiches.is_empty() || !project.unsupported_sandwiches.is_empty();
    section(project, super::sandwich::LIST, sandwiches, &mut out, |out| {
        super::sandwich::write(&project.sandwiches, &project.unsupported_sandwiches, out);
    });

    // Built afresh from the layers and the optimisations; what a caller left of
    // them in the extension is not the truth.
    let extension = WebExtension {
        schema: WEB_EXTENSION_SCHEMA,
        layer_criteria: collect_layer_criteria(&project.laminates),
        optimization_shear: collect_optimization_shear(&project.optimizations),
        ..project.web_extension.clone().unwrap_or_default()
    };
    if !extension.is_empty() && !foreign_extension {
        // Serialising plain data with string keys cannot fail.
        let json = serde_json::to_string(&extension).expect("WebExtension ist serialisierbar");
        out.push_str(&format!(
            "    <{WEB_EXTENSION_TAG} schema=\"{WEB_EXTENSION_SCHEMA}\">{}</{WEB_EXTENSION_TAG}>
",
            to_cdata(&json)
        ));
    }

    for section in &project.unsupported_sections {
        out.push_str("    ");
        out.push_str(&section.xml);
        out.push('\n');
    }

    out.push_str("</elamx>\n");
    super::version::mark(&mut out, root);
    out
}

/// One of the sections this crate knows, with what the file has on the section
/// itself.
fn section(
    project: &Project,
    tag: &str,
    needed: bool,
    out: &mut String,
    content: impl FnOnce(&mut String),
) {
    let unknown = project.unknown.get(tag);
    if !needed && unknown.is_none() {
        return;
    }
    let start = out.len();
    out.push_str(&format!("    <{tag}>\n"));
    unknown::insert_attributes(out, start, unknown);
    content(out);
    for element in unknown.iter().flat_map(|u| &u.elements) {
        out.push_str(&format!("        {}\n", element.xml));
    }
    out.push_str(&format!("    </{tag}>\n"));
}

fn write_laminate(
    entry: &ProjectLaminate,
    unknown_by_key: &BTreeMap<String, Unknown>,
    out: &mut String,
) {
    let lam: &Laminate = &entry.laminate;
    let start = out.len();
    out.push_str(&format!(
        "        <laminate invert_z=\"{}\" name=\"{}\" offset=\"{}\" symmetric=\"{}\" uuid=\"{}\" with_middle_layer=\"{}\">\n",
        lam.invert_z,
        escape(&lam.name),
        num(lam.offset),
        lam.symmetric,
        escape(&lam.id),
        lam.with_middle_layer,
    ));
    unknown::insert_attributes(out, start, unknown_by_key.get(&unknown::key("laminate", &lam.id)));

    for layer in &lam.layers {
        let start = out.len();
        out.push_str(&format!(
            "            <layer name=\"{}\" uuid=\"{}\">\n",
            escape(&layer.name),
            escape(&layer.id)
        ));
        tag(out, 16, "thickness", &num(layer.thickness));
        tag(out, 16, "angle", &num(layer.angle()));
        tag(out, 16, "material", &escape(&layer.material_id));
        // An unmapped criterion id cannot round-trip, so fall back to the
        // format's own default rather than writing something eLamX would
        // silently reinterpret.
        let criterion = layer
            .criterion_id
            .as_deref()
            .and_then(naming::criterion_to_java)
            .unwrap_or_else(|| naming::criterion_to_java(crate::failure::PUCK_ID).unwrap());
        tag(out, 16, "criterion", criterion);
        if layer.criterion_level != 1.0 {
            tag(out, 16, "criterion_level", &num(layer.criterion_level));
        }
        if let Some(java) = second_criterion(layer) {
            let level = layer.extra_levels.first().copied().unwrap_or(1.0);
            out.push_str(&format!("                <criterion2 level=\"{}\">{java}</criterion2>\n", num(level)));
        }
        out.push_str("            </layer>\n");
        if !unknown_by_key.is_empty() {
            let key = unknown::layer_key(&lam.id, &layer.id);
            unknown::insert(out, start, unknown_by_key.get(&key));
        }
    }

    for calculation in &entry.calculations {
        let start = out.len();
        write_calculation(calculation, out);
        unknown::insert(out, start, Some(&calculation.unknown));
    }
    for buckling in &entry.bucklings {
        let start = out.len();
        write_buckling(buckling, out);
        unknown::insert(out, start, Some(&buckling.unknown));
    }
    for analysis in &entry.last_ply_failures {
        let start = out.len();
        write_last_ply_failure(analysis, out);
        unknown::insert(out, start, Some(&analysis.unknown));
    }
    for analysis in &entry.pressure_vessels {
        let start = out.len();
        write_pressure_vessel(analysis, out);
        unknown::insert(out, start, Some(&analysis.unknown));
    }
    for analysis in &entry.deformations {
        let start = out.len();
        write_deformation(analysis, out);
        unknown::insert(out, start, Some(&analysis.unknown));
    }
    for analysis in &entry.vibrations {
        let start = out.len();
        write_vibration(analysis, out);
        unknown::insert(out, start, Some(&analysis.unknown));
    }
    for analysis in &entry.spring_ins {
        let start = out.len();
        write_spring_in(analysis, out);
        unknown::insert(out, start, Some(&analysis.unknown));
    }
    for analysis in &entry.cutouts {
        let start = out.len();
        write_cutout(analysis, out);
        unknown::insert(out, start, Some(&analysis.unknown));
    }
    for joint in &entry.bolted_joints {
        let start = out.len();
        details::write_bolted_joint(joint, out);
        unknown::insert(out, start, Some(&joint.unknown));
    }
    for joint in &entry.bonded_joints {
        let start = out.len();
        details::write_bonded_joint(joint, out);
        unknown::insert(out, start, Some(&joint.unknown));
    }
    for profile in &entry.profiles {
        let start = out.len();
        details::write_profile(profile, out);
        unknown::insert(out, start, Some(&profile.unknown));
    }
    for raw in &entry.unsupported_modules {
        out.push_str("            ");
        out.push_str(&raw.xml);
        out.push('\n');
    }

    out.push_str("        </laminate>\n");
}

/// The load tags a `<calculation>` carries.
fn write_loads(l: &Loads, indent: usize, out: &mut String) {
    for (name, value) in [
        ("n_x", l.n_x),
        ("n_y", l.n_y),
        ("n_xy", l.n_xy),
        ("m_x", l.m_x),
        ("m_y", l.m_y),
        ("m_xy", l.m_xy),
    ] {
        tag(out, indent, name, &num(value));
    }
    tag(out, indent, "deltat", &num(l.delta_t));
    tag(out, indent, "deltah", &num(l.delta_h));
}

fn write_calculation(calculation: &NamedCalculation, out: &mut String) {
    let l = &calculation.loads;
    let s = &calculation.strains;
    out.push_str(&format!(
        "            <calculation name=\"{}\">\n",
        escape(&calculation.name)
    ));
    write_clt_input(l, s, &calculation.use_strain, calculation.keep_hygrothermal_constant, out);
    write_transverse(&calculation.transverse, out);
    out.push_str("            </calculation>\n");
}

fn write_transverse(forces: &TransverseForces, out: &mut String) {
    for (name, value) in [("q_x", forces.q_x), ("q_y", forces.q_y)] {
        if value != 0.0 {
            tag(out, 16, name, &num(value));
        }
    }
}

/// The Java name of a layer's first extra criterion, which eLamX 3.3 knows.
pub(super) fn second_criterion(layer: &crate::model::Layer) -> Option<&'static str> {
    naming::criterion_to_java(layer.extra_criteria.first()?)
}

/// The tags a `<calculation>` carries, shared with the optimisation's CLT
/// constraint: eLamX writes and reads both with one function, and refuses the
/// file when a strain is missing.
fn write_clt_input(
    l: &Loads,
    s: &Strains,
    use_strain: &[bool; 6],
    keep_hygrothermal_constant: bool,
    out: &mut String,
) {
    // What could not be calculated is NaN. It is worked out again when the file
    // is opened, and no program could read it there.
    let solved = |v: f64| if v.is_nan() { 0.0 } else { v };
    let l = Loads {
        n_x: solved(l.n_x),
        n_y: solved(l.n_y),
        n_xy: solved(l.n_xy),
        m_x: solved(l.m_x),
        m_y: solved(l.m_y),
        m_xy: solved(l.m_xy),
        ..*l
    };
    write_loads(&l, 16, out);
    for (i, use_strain) in use_strain.iter().enumerate() {
        tag(out, 16, &format!("useStrain{i}"), &use_strain.to_string());
    }
    // Only when it is on, as eLamX does: otherwise the file stays readable
    // for, and the same as from, a version before 3.3.
    if keep_hygrothermal_constant {
        tag(out, 16, "keepHygrothermalConstant", "true");
    }
    for (name, value) in [
        ("epsilon_x", s.epsilon_x),
        ("epsilon_y", s.epsilon_y),
        ("gamma_xy", s.gamma_xy),
        ("kappa_x", s.kappa_x),
        ("kappa_y", s.kappa_y),
        ("kappa_xy", s.kappa_xy),
    ] {
        tag(out, 16, name, &num(solved(value)));
    }
}

/// Only when it is not the beam's, which a file that says nothing means.
fn write_ansatz(ansatz: Ansatz, out: &mut String) {
    if ansatz != Ansatz::Beam {
        tag(out, 16, "ansatz", naming::ansatz_to_java(ansatz));
    }
}

/// The tags a `<buckling>` carries, shared with the optimisation constraint.
fn write_buckling_input(b: &BucklingInput, out: &mut String) {
    tag(out, 16, "n_x", &num(b.n_x));
    tag(out, 16, "n_y", &num(b.n_y));
    tag(out, 16, "n_xy", &num(b.n_xy));
    tag(out, 16, "length", &num(b.length));
    tag(out, 16, "width", &num(b.width));
    tag(out, 16, "bcx", &naming::boundary_to_index(b.bc_x).to_string());
    tag(out, 16, "bcy", &naming::boundary_to_index(b.bc_y).to_string());
    tag(out, 16, "m", &b.m.to_string());
    tag(out, 16, "n", &b.n.to_string());
    tag(out, 16, "dmatrixservice", naming::d_matrix_to_java(b.d_matrix));
    write_ansatz(b.ansatz, out);
    if b.stiffeners_carry_load {
        tag(out, 16, "stiffenerLoad", "true");
    }
    write_stiffeners(&b.stiffeners, out);
}

fn write_buckling(buckling: &NamedBuckling, out: &mut String) {
    out.push_str(&format!(
        "            <buckling name=\"{}\">\n",
        escape(&buckling.name)
    ));
    write_buckling_input(&buckling.input, out);
    out.push_str("            </buckling>\n");
}

fn write_last_ply_failure(analysis: &NamedLastPlyFailure, out: &mut String) {
    let input = &analysis.input;
    out.push_str(&format!(
        "            <lastplyfailure name=\"{}\">\n",
        escape(&analysis.name)
    ));
    for (name, value) in [
        ("n_x", input.loads.n_x),
        ("n_y", input.loads.n_y),
        ("n_xy", input.loads.n_xy),
        ("m_x", input.loads.m_x),
        ("m_y", input.loads.m_y),
        ("m_xy", input.loads.m_xy),
    ] {
        tag(out, 16, name, &num(value));
    }
    tag(out, 16, "degradationFactor", &num(input.degradation_factor));
    tag(
        out,
        16,
        "degradeAllOnFibreFailure",
        &input.degrade_all_on_fibre_failure.to_string(),
    );
    tag(out, 16, "epsilon_crit", &num(input.epsilon_crit));
    tag(out, 16, "j_a", &num(input.j_a));
    // eLamX 3.3 added these three and writes them only when they say something.
    if input.loads.delta_t != 0.0 {
        tag(out, 16, "deltat", &num(input.loads.delta_t));
    }
    if input.loads.delta_h != 0.0 {
        tag(out, 16, "deltah", &num(input.loads.delta_h));
    }
    if input.keep_hygrothermal_constant {
        tag(out, 16, "keepHygrothermalConstant", "true");
    }
    out.push_str("            </lastplyfailure>\n");
}

fn write_vibration(analysis: &NamedVibration, out: &mut String) {
    let input = &analysis.input;
    out.push_str(&format!(
        "            <vibration name=\"{}\">\n",
        escape(&analysis.name)
    ));
    tag(out, 16, "length", &num(input.length));
    tag(out, 16, "width", &num(input.width));
    tag(out, 16, "bcx", &naming::boundary_to_index(input.bc_x).to_string());
    tag(out, 16, "bcy", &naming::boundary_to_index(input.bc_y).to_string());
    tag(out, 16, "m", &input.m.to_string());
    tag(out, 16, "n", &input.n.to_string());
    tag(out, 16, "dmatrixservice", naming::d_matrix_to_java(input.d_matrix));
    write_ansatz(input.ansatz, out);
    write_stiffeners(&input.stiffeners, out);
    out.push_str("            </vibration>\n");
}

/// `<optimization>`, in eLamX's own tag order.
///
/// A constraint carries the whole input of the analysis it constrains, so its
/// body is written by the very same functions the laminate modules use - which
/// is the whole reason those were split out. Both sit four levels deep, so the
/// bodies are taken as they are.
///
/// `with_shear` writes the transverse forces into the optimisation, where eLamX
/// deletes them: only for a file whose `<webExtension>` has to stay as it is.
fn write_optimization(optimization: &NamedOptimization, with_shear: bool, out: &mut String) {
    let input = &optimization.input;
    out.push_str(&format!(
        "        <optimization name=\"{}\">\n",
        escape(&optimization.name)
    ));
    tag(out, 12, "angletype", &optimization.angle_type.to_string());
    // Both codes arrive as text in the project JSON, so an unknown one is the
    // caller's data, not a broken invariant, and panicking here would take
    // the whole save with it. Fallen back on the format's defaults instead,
    // as a layer's criterion is: the first search the original lists, and
    // Puck.
    let optimizer = naming::optimizer_to_java(&optimization.optimizer)
        .unwrap_or_else(|| naming::optimizer_to_java("sequential").unwrap());
    tag(out, 12, "optimizer", optimizer);
    tag(out, 12, "thickness", &num(input.thickness));
    tag(out, 12, "material", &escape(&input.material_id));
    let criterion = naming::criterion_to_java(&input.criterion_id)
        .unwrap_or_else(|| naming::criterion_to_java(crate::failure::PUCK_ID).unwrap());
    tag(out, 12, "criterion", criterion);
    tag(out, 12, "symmetriclaminat", &input.symmetric.to_string());

    out.push_str(&format!(
        "            <angles number=\"{}\">\n",
        input.angles.len()
    ));
    for (i, angle) in input.angles.iter().enumerate() {
        tag(out, 16, &format!("angle{i}"), &num(*angle));
    }
    out.push_str("            </angles>\n");

    for constraint in &input.constraints {
        let kind = constraint_code(constraint);
        out.push_str(&format!(
            "            <minimalReserverFactorCalculator classname=\"{}\">\n",
            naming::constraint_to_java(kind).expect("every constraint has a Java class name")
        ));
        // The misspelling above is the original's. The format is what it is.
        //
        // A constraint body is written at the same indentation as the module
        // it comes from: a laminate's module sits two levels deep and its body
        // four, and so does an optimisation's constraint body. So the bodies
        // are reused as they are.
        let mut body = String::new();
        match constraint {
            Constraint::Clt { loads, strains, use_strain, keep_hygrothermal_constant, transverse } => {
                write_clt_input(loads, strains, use_strain, *keep_hygrothermal_constant, &mut body);
                if with_shear {
                    write_transverse(transverse, &mut body);
                }
            }
            Constraint::Buckling { input } => write_buckling_input(input, &mut body),
            Constraint::Deformation { input } => write_deformation_input(input, &mut body),
            Constraint::PressureVessel { input } => write_pressure_vessel_input(input, "", &mut body),
            Constraint::Tube { input } => write_tube_input(input, &mut body),
        }
        out.push_str(&body);
        out.push_str("            </minimalReserverFactorCalculator>\n");
    }

    out.push_str("        </optimization>\n");
}

fn constraint_code(constraint: &Constraint) -> &'static str {
    match constraint {
        Constraint::Clt { .. } => "clt",
        Constraint::Buckling { .. } => "buckling",
        Constraint::Deformation { .. } => "deformation",
        Constraint::PressureVessel { .. } => "pressure_vessel",
        Constraint::Tube { .. } => "tube",
    }
}

/// `<cutout>`, in eLamX's own tag order - the loads first, then the sample
/// count, then the shape as a nested element with its Java class name.
fn write_cutout(analysis: &NamedCutout, out: &mut String) {
    let input = &analysis.input;
    out.push_str(&format!(
        "            <cutout name=\"{}\">
",
        escape(&analysis.name)
    ));
    for (name, value) in [
        ("n_xx", input.n_x),
        ("n_yy", input.n_y),
        ("n_xy", input.n_xy),
        ("m_xx", input.m_x),
        ("m_yy", input.m_y),
        ("m_xy", input.m_xy),
    ] {
        tag(out, 16, name, &num(value));
    }
    tag(out, 16, "val", &input.values.to_string());
    out.push_str(&format!(
        "                <CutoutGeometry name=\"{}\" classname=\"{}\">
",
        escape(shape_name(input.geometry)),
        naming::cutout_shape_to_java(input.geometry.code())
            .expect("every cutout shape has a Java class name")
    ));
    // Only the numeric properties travel as elements, in the order the shape
    // declares them: A, then B where there is one, then the term count.
    tag(out, 20, "A", &num(input.geometry.a()));
    if matches!(
        input.geometry,
        CutoutGeometry::Elliptical { .. } | CutoutGeometry::Rectangular { .. }
    ) {
        tag(out, 20, "B", &num(input.geometry.b()));
    }
    if let CutoutGeometry::Square { terms, .. } | CutoutGeometry::Rectangular { terms, .. } =
        input.geometry
    {
        tag(out, 20, "Terme", &terms.to_string());
    }
    out.push_str("                </CutoutGeometry>
");
    details::write_notch(&input.notch, out);
    out.push_str("            </cutout>
");
}

/// The name eLamX gives a freshly created shape, from its resource bundle.
/// English, as for the spring-in models, and decoration either way.
fn shape_name(geometry: CutoutGeometry) -> &'static str {
    match geometry {
        CutoutGeometry::Circular { .. } => "Circular cutout",
        CutoutGeometry::Elliptical { .. } => "Elliptic cutout",
        CutoutGeometry::Square { .. } => "Square cutout",
        CutoutGeometry::Rectangular { .. } => "Rectangular cutout",
    }
}

/// `<springIn>`, in eLamX's own tag order - alphabetical, because
/// `LoadSaveLaminateHookImpl` writes them that way and a diff against a file
/// the desktop saved should be empty.
fn write_spring_in(analysis: &NamedSpringIn, out: &mut String) {
    let input = &analysis.input;
    out.push_str(&format!(
        "            <springIn name=\"{}\">
",
        escape(&analysis.name)
    ));
    tag(out, 16, "alphat_thick", &num(input.alphat_thick));
    tag(out, 16, "angle", &num(input.angle));
    tag(out, 16, "baseTemp", &num(input.base_temp));
    tag(out, 16, "hardeningTemp", &num(input.hardening_temp));
    tag(out, 16, "radius", &num(input.radius));
    tag(
        out,
        16,
        "useAutoCalcAlphat_thick",
        &input.use_auto_calc_alphat_thick.to_string(),
    );
    tag(
        out,
        16,
        "zeroDegAsCircumDir",
        &input.zero_deg_as_circum_dir.to_string(),
    );
    if input.opening_moment != 0.0 {
        tag(out, 16, "opening_moment", &num(input.opening_moment));
    }
    out.push_str(&format!(
        "                <SpringInModel name=\"{}\" classname=\"{}\">
",
        escape(&input.model_name),
        naming::spring_in_model_to_java(input.model.code())
            .expect("every spring-in model has a Java class name")
    ));
    // Only the numeric properties are written, and in the order the model
    // declares them - eps_cr first. The model's name is a String property and
    // travels as an attribute instead, which is why it is not repeated here.
    if let SpringInModel::EnhancedRadford { eps_circumferential, eps_thickness } = input.model {
        tag(out, 20, "eps_cr", &num(eps_thickness));
        tag(out, 20, "eps_cu", &num(eps_circumferential));
    }
    out.push_str("                </SpringInModel>
");
    out.push_str("            </springIn>
");
}

/// The tags a `<deformation>` carries, shared with the optimisation
/// constraint.
fn write_deformation_input(input: &DeformationInput, out: &mut String) {
    tag(out, 16, "length", &num(input.length));
    tag(out, 16, "width", &num(input.width));
    tag(out, 16, "bcx", &naming::boundary_to_index(input.bc_x).to_string());
    tag(out, 16, "bcy", &naming::boundary_to_index(input.bc_y).to_string());
    tag(out, 16, "m", &input.m.to_string());
    tag(out, 16, "n", &input.n.to_string());
    tag(out, 16, "dmatrixservice", naming::d_matrix_to_java(input.d_matrix));
    write_ansatz(input.ansatz, out);
    // eLamX writes this on every deformation element, used or not.
    tag(out, 16, "maxDisplacement", &num(input.max_displacement_z));

    for load in &input.loads {
        match load.load {
            TransverseLoad::Point { x, y, force } => {
                out.push_str(&format!(
                    "                <pointload name=\"{}\">\n",
                    escape(&load.name)
                ));
                tag(out, 20, "xposition", &num(x));
                tag(out, 20, "yposition", &num(y));
                tag(out, 20, "force", &num(force));
                out.push_str("                </pointload>\n");
            }
            TransverseLoad::Surface { force } => {
                out.push_str(&format!(
                    "                <surfaceLoad_const_full name=\"{}\">\n",
                    escape(&load.name)
                ));
                tag(out, 20, "force", &num(force));
                out.push_str("                </surfaceLoad_const_full>\n");
            }
        }
    }

    write_stiffeners(&input.stiffeners, out);
}

fn write_deformation(analysis: &NamedDeformation, out: &mut String) {
    out.push_str(&format!(
        "            <deformation name=\"{}\">\n",
        escape(&analysis.name)
    ));
    write_deformation_input(&analysis.input, out);
    out.push_str("            </deformation>\n");
}

/// The tags a `<pressurevessel>` carries, shared with the optimisation
/// constraint.
fn write_pressure_vessel_input(input: &PressureVesselInput, prefix: &str, out: &mut String) {
    tag(out, 16, &format!("{prefix}pressure"), &num(input.pressure));
    tag(out, 16, &format!("{prefix}radius"), &num(input.radius));
    tag(
        out,
        16,
        &format!("{prefix}radiustype"),
        match input.radius_type {
            RadiusType::Inner => "1",
            RadiusType::Mean => "2",
            RadiusType::Outer => "4",
        },
    );
}

fn write_tube_input(input: &PressureVesselInput, out: &mut String) {
    write_pressure_vessel_input(input, "tube_", out);
    tag(out, 16, "axial_force", &num(input.axial_force));
    tag(out, 16, "bending_moment", &num(input.bending_moment));
    tag(out, 16, "torque", &num(input.torque));
    if let Some(length) = input.length {
        tag(out, 16, "length", &num(length));
    }
    tag(out, 16, "end_caps", &input.end_caps.to_string());
}

fn write_pressure_vessel(analysis: &NamedPressureVessel, out: &mut String) {
    let tube = analysis.input.is_tube();
    let element = if tube { "tube" } else { "pressurevessel" };
    out.push_str(&format!(
        "            <{element} name=\"{}\">\n",
        escape(&analysis.name)
    ));
    if tube {
        write_tube_input(&analysis.input, out);
    } else {
        write_pressure_vessel_input(&analysis.input, "", out);
    }
    out.push_str(&format!("            </{element}>\n"));
}

fn write_fibre(fibre: &Fibre, out: &mut String) {
    out.push_str(&format!(
        "        <fibre class=\"de.elamx.micromechanics.Fiber\" name=\"{}\" uuid=\"{}\">\n",
        escape(&fibre.name),
        escape(&fibre.id)
    ));
    for (name, value) in [
        ("Epar", fibre.e_par),
        ("Enor", fibre.e_nor),
        ("nue12", fibre.nue12),
        ("G", fibre.g),
        ("G13", fibre.g13),
        ("G23", fibre.g23),
        ("rho", fibre.rho),
        ("alphaTPar", fibre.alpha_t_par),
        ("alphaTNor", fibre.alpha_t_nor),
        ("betaPar", fibre.beta_par),
        ("betaNor", fibre.beta_nor),
    ] {
        tag(out, 12, name, &num(value));
    }
    out.push_str("        </fibre>\n");
}

fn write_matrix(matrix: &MatrixMaterial, out: &mut String) {
    out.push_str(&format!(
        "        <matrix class=\"de.elamx.micromechanics.Matrix\" name=\"{}\" uuid=\"{}\">\n",
        escape(&matrix.name),
        escape(&matrix.id)
    ));
    // No <G>: it follows from E and nue, and eLamX has never written one.
    for (name, value) in [
        ("E", matrix.e),
        ("nue", matrix.nue),
        ("rho", matrix.rho),
        ("alpha", matrix.alpha),
        ("beta", matrix.beta),
    ] {
        tag(out, 12, name, &num(value));
    }
    out.push_str("        </matrix>\n");
}

fn write_material(material: &Material, out: &mut String) {
    let class = match material.micro {
        Some(_) => naming::MICRO_MATERIAL,
        None => naming::MATERIAL,
    };
    out.push_str(&format!(
        "        <material class=\"{class}\" name=\"{}\" uuid=\"{}\"{}>\n",
        escape(&material.name),
        escape(&material.id),
        details::origin_attributes(material)
    ));

    // First, in the original's order: which fibre, which matrix, how much of
    // each. The properties below are then the numbers those produced - eLamX
    // writes the COMPUTED values, not whatever was typed in before a model
    // was chosen, and that is what lets a program without the micromechanics
    // module still open the file and get the same laminate.
    if let Some(micro) = &material.micro {
        tag(out, 12, "fibre", &escape(&micro.fibre_id));
        tag(out, 12, "matrix", &escape(&micro.matrix_id));
        tag(out, 12, "phi", &num(micro.phi));
    }
    for (name, value) in [
        ("Epar", material.e_par),
        ("Enor", material.e_nor),
        ("nue12", material.nue12),
        ("G", material.g),
        ("G13", material.g13),
        ("G23", material.g23),
        ("rho", material.rho),
        ("alphaTPar", material.alpha_t_par),
        ("alphaTNor", material.alpha_t_nor),
        ("betaPar", material.beta_par),
        ("betaNor", material.beta_nor),
        ("RParTen", material.r_par_ten),
        ("RParCom", material.r_par_com),
        ("RNorTen", material.r_nor_ten),
        ("RNorCom", material.r_nor_com),
        ("RShear", material.r_shear),
    ] {
        tag(out, 12, name, &num(value));
    }

    // The model choice, after the values it produced.
    if let Some(micro) = &material.micro {
        for (name, model) in [
            ("Epar_micromechmodel", micro.e_par_model),
            ("Enor_micromechmodel", micro.e_nor_model),
            ("Nue12_micromechmodel", micro.nue12_model),
            ("G_micromechmodel", micro.g_model),
            ("Rho_micromechmodel", micro.rho_model),
        ] {
            tag(out, 12, name, naming::micro_model_to_java(model));
        }
    }

    // Sorted, because `additional_values` is a HashMap and an arbitrary order
    // would make two saves of the same project differ.
    let mut extras: Vec<(&String, &f64)> = material.additional_values.iter().collect();
    extras.sort_by(|a, b| a.0.cmp(b.0));
    for (key, value) in extras {
        // Keys this crate does not know were read from the file under their
        // Java name and go back out unchanged.
        let java = naming::additional_value_to_java(key).unwrap_or(key.as_str());
        // Of these, 0 means not given.
        let missing = *value == 0.0 && [R13, R23, R33T].contains(&key.as_str());
        if is_tag_name(java) && !missing {
            tag(out, 12, java, &num(*value));
        }
    }
    for (name, text) in &material.notes {
        if is_tag_name(name) {
            tag(out, 12, name, &escape(text));
        }
    }

    out.push_str("        </material>\n");
}

// ---------------------------------------------------------------------------

/// The `<Stiffener>` children, after the analysis input and after the loads -
/// the position `LoadSaveLaminateHookImpl.store` puts them in.
///
/// The property tag names are the Java field names, because `LoadSaveStiffeners`
/// derives them by reflection from `getPropertyDefinitions()`; their ORDER is
/// that array's order, so a file written here is a small diff against one
/// written by eLamX rather than a reshuffle.
fn write_stiffeners(stiffeners: &[Stiffener], out: &mut String) {
    for stiffener in stiffeners {
        let class = naming::stiffener_profile_to_java(stiffener.geometry.code())
            .expect("every stiffener profile has a Java class name");
        out.push_str(&format!(
            "                <Stiffener name=\"{}\" classname=\"{}\">
",
            escape(&stiffener.name),
            class
        ));
        tag(out, 20, "position", &num(stiffener.position));
        tag(out, 20, "direction", &stiffener.direction.java_index().to_string());
        match stiffener.geometry {
            StiffenerGeometry::Direct { e, i, g, j, a, rho } => {
                for (name, value) in [("E", e), ("I", i), ("G", g), ("J", j), ("Rho", rho), ("A", a)]
                {
                    tag(out, 20, name, &num(value));
                }
            }
            StiffenerGeometry::IProfile { w1, t1, e, g, rho } => {
                for (name, value) in [("w1", w1), ("t1", t1), ("E", e), ("G", g), ("Rho", rho)] {
                    tag(out, 20, name, &num(value));
                }
            }
            StiffenerGeometry::TProfile { w1, t1, w2, t2, e, g, rho } => {
                for (name, value) in [
                    ("w1", w1),
                    ("t1", t1),
                    ("w2", w2),
                    ("t2", t2),
                    ("E", e),
                    ("G", g),
                    ("Rho", rho),
                ] {
                    tag(out, 20, name, &num(value));
                }
            }
        }
        out.push_str("                </Stiffener>
");
    }
}

/// Whether a key can stand as an element name. Everything read from a file
/// can; one that cannot would make the whole project unreadable.
pub(super) fn is_tag_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_alphanumeric() || "_-.".contains(c))
}

pub(super) fn tag(out: &mut String, indent: usize, name: &str, value: &str) {
    const SPACES: &str = "                    ";
    out.push_str(&SPACES[..indent]);
    out.push('<');
    out.push_str(name);
    out.push('>');
    out.push_str(value);
    out.push_str("</");
    out.push_str(name);
    out.push_str(">\n");
}

/// Java's `Double.toString`, except that -0.0 is written as 0.0: the sign is
/// noise in a diff.
pub(super) fn num(value: f64) -> String {
    if value == 0.0 {
        return "0.0".to_string();
    }
    java_double(value)
}

pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // As they stand, the reader of an attribute sees a blank for each.
            '\n' | '\r' | '\t' => out.push_str(&format!("&#{};", c as u32)),
            // Characters XML has no way to write; one would spoil the file.
            c if c < ' ' || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            _ => out.push(c),
        }
    }
    out
}
