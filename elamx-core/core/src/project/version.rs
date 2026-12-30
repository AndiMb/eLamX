//! The `version` of an `.elamx` file: 1, or 2 where the file holds something
//! that eLamX 3.3 would leave out of its results or lose when it saves.
//!
//! eLamX 3.1 to 3.3 refuse a 2, which is better than a wrong reserve factor.
//! Everything else stays 1 and so remains readable there. eLamX decides by the
//! same list, on the finished document and anew at every save.

use super::read::{finite, ReadError, Result};
use roxmltree::{Document, Node};

/// The newest format this crate reads.
pub const NEWEST: f64 = 2.0;

/// Element and parent of what makes a file a 2.
const NEEDS_2: [(&str, &str); 13] = [
    ("layer", "criterion_level"),
    ("layer", "criterion2"),
    ("calculation", "q_x"),
    ("calculation", "q_y"),
    ("springIn", "opening_moment"),
    ("cutout", "notch_method"),
    ("cutout", "notch_strength0"),
    ("cutout", "notch_distance"),
    ("cutout", "notch_width"),
    ("laminate", "tube"),
    ("laminate", "boltedjoint"),
    ("laminate", "bondedjoint"),
    ("laminate", "profile"),
];

/// The version of a file, 1 where it names none. eLamX reads a "2.0" as well.
pub(super) fn read(root: Node) -> Result<String> {
    let text = root.attribute("version").unwrap_or_default().trim();
    if text.is_empty() {
        return Ok("1".to_string());
    }
    let version = finite(text).ok_or_else(|| ReadError::NotANumber {
        context: "<elamx version>".to_string(),
        text: text.to_string(),
    })?;
    if version > NEWEST {
        return Err(ReadError::NewerVersion { version: version.to_string() });
    }
    Ok(version.to_string())
}

/// Makes the finished document, whose root element stands at `root` with
/// version 1, a 2 if it has to be one.
pub(super) fn mark(xml: &mut String, root: usize) {
    if Document::parse(xml).is_ok_and(|doc| needs_2(&doc)) {
        let start = root + "<elamx version=\"".len();
        xml.replace_range(start..start + 1, "2");
    }
}

fn needs_2(doc: &Document) -> bool {
    doc.descendants().filter(Node::is_element).any(|node| {
        let Some(parent) = node.parent_element() else { return false };
        let place = (parent.tag_name().name(), node.tag_name().name());
        NEEDS_2.contains(&place) || is_tube_constraint(place, node)
    })
}

fn is_tube_constraint(place: (&str, &str), node: Node) -> bool {
    place == ("optimization", "minimalReserverFactorCalculator") && node.attribute("classname") == super::naming::constraint_to_java("tube")
}
