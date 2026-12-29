//! What a file contains that this crate neither reads nor keeps.
//!
//! Whole sections and modules it does not know travel as raw XML and are
//! written back, and so are numbers and words on a material. What is left is
//! an unknown element INSIDE something this crate does read - a field a newer
//! eLamX added to an analysis. That one is lost on the next save, and it may
//! change what the analysis means, so the user is told.

use super::naming;
use super::web_extension::{ImportNotice, WEB_EXTENSION_TAG};
use roxmltree::Node;
use std::collections::HashSet;

/// The sections under `<elamx>` this crate reads. Every other one is kept as
/// a [`super::RawElement`] in `Project::unsupported_sections`; a module that
/// learns to read one takes it from there with `Project::take_sections`.
pub const SECTIONS: [&str; 6] =
    ["materials", "laminates", "fibres", "matrices", "optimizations", WEB_EXTENSION_TAG];

const LOADS: [&str; 8] = ["n_x", "n_y", "n_xy", "m_x", "m_y", "m_xy", "deltat", "deltah"];
const CLT: [&str; 13] = [
    "useStrain0", "useStrain1", "useStrain2", "useStrain3", "useStrain4", "useStrain5",
    "keepHygrothermalConstant", "epsilon_x", "epsilon_y", "gamma_xy", "kappa_x", "kappa_y",
    "kappa_xy",
];
const PLATE: [&str; 10] = [
    "length", "width", "bcx", "bcy", "m", "n", "dmatrixservice", "wholed", "ansatz", "Stiffener",
];
const BUCKLING: [&str; 4] = ["n_x", "n_y", "n_xy", "stiffenerLoad"];
const DEFORMATION: [&str; 3] = ["maxDisplacement", "pointload", "surfaceLoad_const_full"];
const VESSEL: [&str; 3] = ["pressure", "radius", "radiustype"];

/// What may stand directly under an element, `None` for an element whose
/// content is not checked here.
fn known(node: Node) -> Option<Vec<&'static [&'static str]>> {
    Some(match node.tag_name().name() {
        "laminates" => vec![&["laminate"]],
        "fibres" => vec![&["fibre"]],
        "matrices" => vec![&["matrix"]],
        "materials" => vec![&["material"]],
        "optimizations" => vec![&["optimization"]],
        "layer" => vec![&["thickness", "angle", "material", "criterion"]],
        "fibre" => vec![&[
            "Epar", "Enor", "nue12", "G", "G13", "G23", "rho", "alphaTPar", "alphaTNor",
            "betaPar", "betaNor",
        ]],
        "matrix" => vec![&["E", "nue", "rho", "alpha", "beta"]],
        "calculation" => vec![&LOADS, &CLT],
        "buckling" => vec![&PLATE, &BUCKLING],
        "deformation" => vec![&PLATE, &DEFORMATION],
        "vibration" => vec![&PLATE],
        "pressurevessel" => vec![&VESSEL],
        "lastplyfailure" => vec![
            &LOADS,
            &["degradationFactor", "degradeAllOnFibreFailure", "epsilon_crit", "j_a",
              "keepHygrothermalConstant"],
        ],
        "springIn" => vec![&[
            "alphat_thick", "angle", "baseTemp", "hardeningTemp", "radius",
            "useAutoCalcAlphat_thick", "zeroDegAsCircumDir", "SpringInModel",
        ]],
        "SpringInModel" => vec![&["eps_cr", "eps_cu"]],
        "cutout" => {
            vec![&["n_xx", "n_yy", "n_xy", "m_xx", "m_yy", "m_xy", "val", "CutoutGeometry"]]
        }
        "CutoutGeometry" => vec![&["A", "B", "Terme"]],
        "Stiffener" => vec![&[
            "position", "direction", "E", "I", "G", "J", "A", "Rho", "w1", "t1", "w2", "t2",
        ]],
        "optimization" => vec![&[
            "angletype", "optimizer", "thickness", "material", "criterion", "symmetriclaminat",
            "angles", "minimalReserverFactorCalculator",
        ]],
        "minimalReserverFactorCalculator" => {
            match node.attribute("classname").and_then(naming::constraint_from_java)? {
                "clt" => vec![&LOADS, &CLT],
                "buckling" => vec![&PLATE, &BUCKLING],
                "deformation" => vec![&PLATE, &DEFORMATION],
                _ => vec![&VESSEL],
            }
        }
        _ => return None,
    })
}

/// Collects a notice per kind of element: a field a newer version writes on
/// every one of a thousand layers is one piece of news.
pub(super) fn report(root: Node, notices: &mut Vec<ImportNotice>) {
    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    let mut extensions = 0;
    for section in root.children().filter(|n| n.is_element()) {
        let tag = section.tag_name().name();
        if !SECTIONS.contains(&tag) {
            continue;
        }
        if tag == WEB_EXTENSION_TAG {
            extensions += 1;
            if extensions == 2 {
                notices.push(ignored("elamx", tag));
            }
            continue;
        }
        for node in section.descendants().filter(|n| n.is_element()) {
            let parent = node.tag_name().name();
            if parent == "material" {
                let class = node.attribute("class").unwrap_or_default();
                if !class.is_empty() && !naming::is_material_class(class) {
                    notices.push(ImportNotice::UnknownMaterialClass {
                        material: node.attribute("name").unwrap_or_default().to_string(),
                        class: class.to_string(),
                    });
                }
                for child in node.children().filter(|n| n.is_element()) {
                    let name = child.tag_name().name();
                    if child.children().any(|n| n.is_element()) && seen.insert((parent, name)) {
                        notices.push(ignored(parent, name));
                    }
                }
                continue;
            }
            // Beneath a module that is kept as it stands nothing is lost.
            let Some(allowed) = known(node) else { continue };
            if node.ancestors().skip(1).any(|n| is_kept(n)) {
                continue;
            }
            for child in node.children().filter(|n| n.is_element()) {
                let name = child.tag_name().name();
                if !allowed.iter().any(|tags| tags.contains(&name)) && seen.insert((parent, name)) {
                    notices.push(ignored(parent, name));
                }
            }
        }
    }
}

/// Whether an element is an unknown module of a laminate.
fn is_kept(node: Node) -> bool {
    node.is_element()
        && node.parent_element().is_some_and(|p| p.has_tag_name("laminate"))
        && known(node).is_none()
}

fn ignored(parent: &str, element: &str) -> ImportNotice {
    ImportNotice::IgnoredElement { parent: parent.to_string(), element: element.to_string() }
}
