//! `<sandwiches>`: a section of the project, because a sandwich refers to one or
//! two of its laminates.
//!
//! Reference: eLamX2/Sandwich_UI/src/de/elamx/sandwichui/SandwichLoadSaveHook.java.
//! As there, a missing number takes its default and an item that cannot be read
//! costs only itself; here it also stays in the file.

use super::read::{attr, raw, text};
use super::unknown;
use super::web_extension::ImportNotice;
use super::write::{escape, num, tag};
use super::{NamedSandwich, RawElement, SandwichPanel};
use crate::sandwich::{EdgeSupport, SandwichInput, SandwichMesh, SandwichStructure, SANDWICH_VALUES};
use roxmltree::Node;

pub(super) const LIST: &str = "sandwiches";
const ITEM: &str = "sandwich";

/// The names of eLamX's enums.
const STRUCTURES: [(&str, SandwichStructure); 2] = [("PLATE", SandwichStructure::Plate), ("BENDING", SandwichStructure::Bending)];
const MESHES: [(&str, SandwichMesh); 3] = [("COARSE", SandwichMesh::Coarse), ("MEDIUM", SandwichMesh::Medium), ("FINE", SandwichMesh::Fine)];
const SUPPORTS: [(&str, EdgeSupport); 3] = [("FREE", EdgeSupport::Free), ("SIMPLE", EdgeSupport::Simple), ("CLAMPED", EdgeSupport::Clamped)];

fn value<T: Copy>(names: &[(&str, T)], name: &str) -> Option<T> {
    names.iter().find(|n| n.0 == name).map(|n| n.1)
}

fn name<T: PartialEq>(names: &'static [(&str, T)], value: T) -> &'static str {
    names.iter().find(|n| n.1 == value).map_or("", |n| n.0)
}

/// The sandwiches of the file; what cannot be read goes to `unsupported` as it is.
pub(super) fn read(root: Node, unsupported: &mut Vec<RawElement>, notices: &mut Vec<ImportNotice>) -> Vec<NamedSandwich> {
    let mut found = Vec::new();
    for node in root.children().filter(|n| n.has_tag_name(LIST)).flat_map(|n| n.children()).filter(|n| n.is_element()) {
        let result = if node.has_tag_name(ITEM) { item(node) } else { Err(node.tag_name().name()) };
        match result {
            Ok(sandwich) => found.push(sandwich),
            Err(field) => {
                notices.push(ImportNotice::UnreadableSandwich {
                    name: attr(node, "name").unwrap_or_default().to_string(),
                    field: field.to_string(),
                });
                unsupported.push(raw(node));
            }
        }
    }
    found
}

/// Whether `read` makes a sandwich of it.
pub(super) fn is_readable(node: Node) -> bool {
    node.has_tag_name(ITEM) && item(node).is_ok()
}

/// Or the name of the first element that is wrong.
fn item<'a>(node: Node<'a, 'a>) -> Result<NamedSandwich, &'a str> {
    let filled = |name: &str| text(node, name).filter(|t| !t.is_empty());
    let mut input = SandwichInput {
        structure: filled("structure").and_then(|t| value(&STRUCTURES, &t)).ok_or("structure")?,
        mesh: filled("mesh").and_then(|t| value(&MESHES, &t)).ok_or("mesh")?,
        ..Default::default()
    };
    let edges: Option<Vec<EdgeSupport>> = filled("edges").unwrap_or_default().split_whitespace().map(|t| value(&SUPPORTS, t)).collect();
    input.edges = edges.and_then(|e| e.try_into().ok()).ok_or("edges")?;
    for quantity in SANDWICH_VALUES {
        let number = match filled(quantity.name) {
            Some(text) => text.parse().map_err(|_| quantity.name)?,
            None => quantity.default,
        };
        if !quantity.allows(number) {
            return Err(quantity.name);
        }
        (quantity.set)(&mut input, number);
    }
    Ok(NamedSandwich {
        name: attr(node, "name").unwrap_or_default().to_string(),
        input: SandwichPanel {
            upper_laminate: filled("upperlaminate").map(String::from),
            lower_laminate: filled("lowerlaminate").map(String::from),
            mirrored: filled("mirrored").is_none_or(|t| t.eq_ignore_ascii_case("true")),
            values: input,
        },
        unknown: Default::default(),
    })
}

pub(super) fn write(sandwiches: &[NamedSandwich], unsupported: &[RawElement], out: &mut String) {
    for NamedSandwich { name: title, input: s, unknown } in sandwiches {
        let start = out.len();
        out.push_str(&format!("        <{ITEM} name=\"{}\">\n", escape(title)));
        tag(out, 12, "structure", name(&STRUCTURES, s.values.structure));
        tag(out, 12, "mesh", name(&MESHES, s.values.mesh));
        tag(out, 12, "edges", &s.values.edges.map(|e| name(&SUPPORTS, e)).join(" "));
        for (name, laminate) in [("upperlaminate", &s.upper_laminate), ("lowerlaminate", &s.lower_laminate)] {
            if let Some(uuid) = laminate {
                tag(out, 12, name, &escape(uuid));
            }
        }
        tag(out, 12, "mirrored", &s.mirrored.to_string());
        for quantity in SANDWICH_VALUES {
            tag(out, 12, quantity.name, &num((quantity.get)(&s.values)));
        }
        out.push_str(&format!("        </{ITEM}>\n"));
        unknown::insert(out, start, Some(unknown));
    }
    for item in unsupported {
        out.push_str(&format!("        {}\n", item.xml));
    }
}
