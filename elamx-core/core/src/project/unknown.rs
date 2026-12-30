//! What a file holds beyond what this crate knows, inside elements it does
//! know: a field a newer eLamX added to an analysis, an attribute of another
//! program.
//!
//! Whole sections and modules travel as [`RawElement`]s of their own. The rest
//! is found by comparison rather than from a list of names: the project just
//! read is written once, and whatever stands in the file and not in that
//! rendering would be lost on the next save. It is kept as [`Unknown`] - on the
//! module it belongs to, or in `Project::unknown` for what has an id - and put
//! back when the file is written. A field this crate learns to read and write
//! leaves the comparison by itself.
//!
//! Kept is not understood: such a field may change what an analysis means, so
//! the user is told ([`ImportNotice::KeptElement`]).

use super::naming;
use super::web_extension::{ImportNotice, WEB_EXTENSION_TAG};
use super::write::{escape, is_tag_name, write_elamx};
use super::{read, sandwich, Project, RawElement};
use roxmltree::Node;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The sections under `<elamx>` this crate reads. Every other one is kept as
/// a [`RawElement`] in `Project::unsupported_sections`.
pub const SECTIONS: [&str; 8] =
    ["materials", "laminates", "fibres", "matrices", "optimizations", "coupontests", sandwich::LIST, WEB_EXTENSION_TAG];

/// Fields that are read, and written only where they say something. Absent
/// from the rendering they are at their default and not lost. `wholed` is what
/// `dmatrixservice` was before.
const LEFT_OUT: [&str; 14] =
    ["notch_method", "criterion_level", "q_x", "q_y", "opening_moment",
     "de.elamx.laminate.Interlaminar.r13", "de.elamx.laminate.Interlaminar.r23", "de.elamx.laminate.Interlaminar.r33t",
     "ansatz", "stiffenerLoad", "keepHygrothermalConstant", "deltat", "deltah", "wholed"];

/// Attributes that are written with a value of this crate's own because nothing
/// computes with them. The file's is put back.
const DECORATION: [(&str, &str); 2] = [("CutoutGeometry", "name"), ("material", "class")];

/// Attributes and elements of one element that this crate does not know.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(default)]
pub struct Unknown {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<UnknownAttribute>>"))]
    pub attributes: Vec<UnknownAttribute>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<RawElement>>"))]
    pub elements: Vec<RawElement>,
    /// The same for the known elements below, as far as they have any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<UnknownInside>>"))]
    pub inside: Vec<UnknownInside>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct UnknownAttribute {
    /// As it stands in the file, prefix included.
    pub name: String,
    pub value: String,
    /// What the prefix stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub namespace: Option<String>,
}

/// [`Unknown`] of an element below, and which one that is: these have no id,
/// and the user may have added, removed or renamed some since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct UnknownInside {
    pub tag: String,
    /// Which of the elements of this tag, and of how many.
    pub index: usize,
    pub count: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub class: Option<String>,
    pub unknown: Unknown,
}

impl Unknown {
    pub fn is_empty(&self) -> bool {
        self.attributes.is_empty() && self.elements.is_empty() && self.inside.is_empty()
    }

    fn add(&mut self, more: Unknown) {
        for attribute in more.attributes {
            if !self.attributes.iter().any(|a| a.name == attribute.name) {
                self.attributes.push(attribute);
            }
        }
        self.elements.extend(more.elements);
        self.inside.extend(more.inside);
    }
}

/// The key of something with an id in `Project::unknown`.
pub(super) fn key(tag: &str, id: &str) -> String {
    format!("{tag}/{id}")
}

/// The key of a layer, whose id is only unique within its laminate.
pub(super) fn layer_key(laminate: &str, layer: &str) -> String {
    format!("laminate/{laminate}/layer/{layer}")
}

// ---------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------

/// Finds what the project does not carry of the file it was read from.
pub(super) fn attach(root: Node, project: &mut Project, notices: &mut Vec<ImportNotice>) {
    let rendering = write_elamx(project);
    // What this crate writes is XML; a test over random and damaged files
    // holds it to that.
    let Ok(document) = read::parse_document(&rendering) else {
        debug_assert!(false, "the rendering is not XML");
        return;
    };
    let written = document.root_element();
    let mut finder = Finder { notices, seen: HashSet::new() };

    let mut kept: BTreeMap<String, Unknown> = BTreeMap::new();
    let mut keep = |key: String, unknown: Unknown| {
        if !unknown.is_empty() {
            kept.entry(key).or_default().add(unknown);
        }
    };
    keep(
        "elamx".to_string(),
        Unknown { attributes: finder.attributes(root, Some(written)), ..Default::default() },
    );

    let section_of = |tag: &str| written.children().find(|n| n.has_tag_name(tag));
    for (section_tag, item_tag) in [
        ("laminates", "laminate"),
        ("materials", "material"),
        ("fibres", "fibre"),
        ("matrices", "matrix"),
        ("optimizations", "optimization"),
        ("coupontests", "coupontest"),
    ] {
        let target = section_of(section_tag);
        let mut items = target.into_iter().flat_map(|s| elements(s)).filter(|n| n.has_tag_name(item_tag));
        let mut ids = HashSet::new();
        let mut index = 0;
        for section in root.children().filter(|n| n.has_tag_name(section_tag)) {
            let mut own =
                Unknown { attributes: finder.attributes(section, target), ..Default::default() };
            for item in elements(section) {
                if !item.has_tag_name(item_tag) {
                    finder.element(item);
                    own.elements.push(read::raw(item));
                    continue;
                }
                // An exact repetition was dropped on reading.
                let id = item.attribute("uuid").unwrap_or_default();
                if !["laminate", "optimization", "coupontest"].contains(&item_tag)
                    && !id.trim().is_empty()
                    && !ids.insert(id)
                {
                    continue;
                }
                let Some(written) = items.next() else { continue };
                let id = written.attribute("uuid").unwrap_or_default();
                match item_tag {
                    "laminate" => {
                        let attributes = finder.attributes(item, Some(written));
                        keep(key(item_tag, id), Unknown { attributes, ..Default::default() });
                        for (layer, unknown) in finder.laminate(item, written, project, index) {
                            keep(layer_key(id, &layer), unknown);
                        }
                    }
                    "optimization" => {
                        project.optimizations[index].unknown = finder.compare(item, written);
                    }
                    "coupontest" => {
                        project.coupon_tests[index].unknown = finder.compare(item, written);
                    }
                    _ => {
                        let class = item.attribute("class").unwrap_or_default();
                        if item_tag == "material"
                            && !class.is_empty()
                            && !naming::is_material_class(class)
                        {
                            finder.notices.push(ImportNotice::UnknownMaterialClass {
                                material: item.attribute("name").unwrap_or_default().to_string(),
                                class: class.to_string(),
                            });
                        }
                        keep(key(item_tag, id), finder.compare(item, written));
                    }
                }
                index += 1;
            }
            keep(section_tag.to_string(), own);
        }
    }

    // What cannot be read in this section is kept by its own reader.
    let target = section_of(sandwich::LIST);
    let mut items = target.into_iter().flat_map(|s| elements(s)).filter(|n| sandwich::is_readable(*n)).enumerate();
    for section in root.children().filter(|n| n.has_tag_name(sandwich::LIST)) {
        keep(
            sandwich::LIST.to_string(),
            Unknown { attributes: finder.attributes(section, target), ..Default::default() },
        );
        for item in elements(section).filter(|n| sandwich::is_readable(*n)) {
            let Some((index, written)) = items.next() else { continue };
            project.sandwiches[index].unknown = finder.compare(item, written);
        }
    }

    // There is one web extension, and what a second one meant nobody can say.
    if root.children().filter(|n| n.has_tag_name(WEB_EXTENSION_TAG)).count() > 1 {
        finder.notices.push(ImportNotice::IgnoredElement {
            parent: "elamx".to_string(),
            element: WEB_EXTENSION_TAG.to_string(),
        });
    }
    project.unknown = kept;
}

fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(|n| n.is_element())
}

struct Finder<'n> {
    notices: &'n mut Vec<ImportNotice>,
    /// A field a newer version writes on every one of a thousand layers is one
    /// piece of news.
    seen: HashSet<(String, String)>,
}

impl Finder<'_> {
    fn notice(&mut self, parent: &str, element: String) {
        if self.seen.insert((parent.to_string(), element.clone())) {
            self.notices.push(ImportNotice::KeptElement { parent: parent.to_string(), element });
        }
    }

    fn element(&mut self, node: Node) {
        let parent = node.parent_element().map_or("", |p| p.tag_name().name()).to_string();
        self.notice(&parent, node.tag_name().name().to_string());
    }

    /// The modules of a laminate get theirs directly; that of the layers is
    /// returned with their ids.
    fn laminate(
        &mut self,
        source: Node,
        written: Node,
        project: &mut Project,
        index: usize,
    ) -> Vec<(String, Unknown)> {
        // These two share a list.
        let list = |node: Node<'_, '_>| if node.has_tag_name("tube") { "pressurevessel".to_string() } else { node.tag_name().name().to_string() };
        let mut targets: HashMap<String, Vec<Node>> = HashMap::new();
        for node in elements(written) {
            targets.entry(list(node)).or_default().push(node);
        }
        let mut used: HashMap<String, usize> = HashMap::new();
        let mut layers = Vec::new();
        let entry = &mut project.laminates[index];
        for node in elements(source) {
            let tag = list(node);
            let n = used.entry(tag.clone()).or_default();
            let i = *n;
            *n += 1;
            let Some(target) = targets.get(&tag).and_then(|all| all.get(i)).copied() else {
                continue;
            };
            let slot = match tag.as_str() {
                "layer" => {
                    let unknown = self.compare(node, target);
                    if !unknown.is_empty() {
                        layers.push((
                            target.attribute("uuid").unwrap_or_default().to_string(),
                            unknown,
                        ));
                    }
                    continue;
                }
                "calculation" => &mut entry.calculations[i].unknown,
                "buckling" => &mut entry.bucklings[i].unknown,
                "lastplyfailure" => &mut entry.last_ply_failures[i].unknown,
                "pressurevessel" => &mut entry.pressure_vessels[i].unknown,
                "deformation" => &mut entry.deformations[i].unknown,
                "vibration" => &mut entry.vibrations[i].unknown,
                "springIn" => &mut entry.spring_ins[i].unknown,
                "cutout" => &mut entry.cutouts[i].unknown,
                "boltedjoint" => &mut entry.bolted_joints[i].unknown,
                "bondedjoint" => &mut entry.bonded_joints[i].unknown,
                "profile" => &mut entry.profiles[i].unknown,
                // A module kept as it stands.
                _ => continue,
            };
            *slot = self.compare(node, target);
        }
        layers
    }

    /// What `source` holds and `written` does not.
    fn compare(&mut self, source: Node, written: Node) -> Unknown {
        let mut unknown =
            Unknown { attributes: self.attributes(source, Some(written)), ..Default::default() };
        let children: Vec<Node> = elements(source).collect();
        let targets: Vec<Node> = elements(written).collect();
        // Nearly every file has them one for one.
        let aligned = children.len() == targets.len()
            && children.iter().zip(&targets).all(|(a, b)| a.tag_name().name() == b.tag_name().name());
        if aligned && children.iter().all(|c| is_plain(*c)) {
            return unknown;
        }

        let mut by_tag: HashMap<&str, Vec<Node>> = HashMap::new();
        for target in targets {
            by_tag.entry(target.tag_name().name()).or_default().push(target);
        }
        let mut used: HashMap<&str, usize> = HashMap::new();
        for child in children {
            let tag = child.tag_name().name();
            let known = child.tag_name().namespace() == source.tag_name().namespace();
            let same = by_tag.get(tag).filter(|_| known);
            let index = used.get(tag).copied().unwrap_or(0);
            match same.and_then(|all| all.get(index)) {
                Some(target) => {
                    used.insert(tag, index + 1);
                    if is_plain(child) {
                        continue;
                    }
                    let inner = self.compare(child, *target);
                    if !inner.is_empty() {
                        let attribute = |name| target.attribute(name).map(str::to_string);
                        unknown.inside.push(UnknownInside {
                            tag: tag.to_string(),
                            index,
                            count: same.map_or(0, Vec::len),
                            name: attribute("name"),
                            class: attribute("classname"),
                            unknown: inner,
                        });
                    }
                }
                None if known && LEFT_OUT.contains(&tag) && is_plain(child) => {}
                None => {
                    self.element(child);
                    unknown.elements.push(read::raw(child));
                }
            }
        }
        unknown
    }

    fn attributes(&mut self, source: Node, written: Option<Node>) -> Vec<UnknownAttribute> {
        let tag = source.tag_name().name();
        let input = source.document().input_text();
        let mut kept = Vec::new();
        for attribute in source.attributes() {
            let target = written
                .filter(|_| attribute.namespace().is_none())
                .and_then(|w| w.attribute(attribute.name()));
            match target {
                Some(value) => {
                    if value == attribute.value() || !DECORATION.contains(&(tag, attribute.name())) {
                        continue;
                    }
                }
                // Known; it goes once the list can be read.
                None if (tag, attribute.name()) == ("coupontest", super::details::AS_TYPED) => continue,
                None => self.notice(tag, format!("@{}", attribute.name())),
            }
            kept.push(UnknownAttribute {
                name: input[attribute.range_qname()].to_string(),
                value: attribute.value().to_string(),
                namespace: attribute.namespace().map(str::to_string),
            });
        }
        kept
    }
}

/// Text and nothing else.
fn is_plain(node: Node) -> bool {
    node.attributes().len() == 0 && elements(node).next().is_none()
}

// ---------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------

/// The attributes as they go into a start tag, with a blank before each.
/// Names that are none are left out: they would spoil the file.
pub(super) fn attributes_text(attributes: &[UnknownAttribute]) -> String {
    let mut out = String::new();
    let mut declared = HashSet::new();
    let mut names = HashSet::new();
    for attribute in attributes {
        let (prefix, local) = match attribute.name.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, attribute.name.as_str()),
        };
        if !is_tag_name(local) || local == "xmlns" || !names.insert(&attribute.name) {
            continue;
        }
        if let Some(prefix) = prefix {
            if !is_tag_name(prefix) || prefix == "xmlns" {
                continue;
            }
            if prefix != "xml" {
                let Some(namespace) = attribute.namespace.as_ref().filter(|n| !n.is_empty()) else {
                    continue;
                };
                if declared.insert(prefix) {
                    out.push_str(&format!(" xmlns:{prefix}=\"{}\"", escape(namespace)));
                }
            }
        }
        out.push_str(&format!(" {}=\"{}\"", attribute.name, escape(&attribute.value)));
    }
    out
}

/// Puts the attributes into the start tag that begins at `start`. For the
/// elements whose content is written piece by piece.
pub(super) fn insert_attributes(out: &mut String, start: usize, unknown: Option<&Unknown>) {
    let Some(unknown) = unknown.filter(|u| !u.attributes.is_empty()) else { return };
    // Every value this crate writes has its `>` escaped.
    if let Some(end) = out[start..].find('>') {
        out.insert_str(start + end, &attributes_text(&unknown.attributes));
    }
}

/// Puts everything back into the element written from `start` on.
pub(super) fn insert(out: &mut String, start: usize, unknown: Option<&Unknown>) {
    let Some(unknown) = unknown.filter(|u| !u.is_empty()) else { return };
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    {
        let fragment = &out[start..];
        let Ok(document) = read::parse_document(fragment) else { return };
        collect(document.root_element(), fragment, unknown, &mut edits);
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, text) in edits {
        out.replace_range(start + range.start..start + range.end, &text);
    }
}

fn collect(node: Node, text: &str, unknown: &Unknown, edits: &mut Vec<(std::ops::Range<usize>, String)>) {
    let range = node.range();
    let mut added = Vec::new();
    for attribute in &unknown.attributes {
        match node.attribute_node(attribute.name.as_str()) {
            None => added.push(attribute.clone()),
            Some(own) if DECORATION.contains(&(node.tag_name().name(), own.name())) => {
                edits.push((own.range_value(), escape(&attribute.value)));
            }
            Some(_) => {}
        }
    }
    let attributes = attributes_text(&added);
    if !attributes.is_empty() {
        if let Some(end) = text[range.clone()].find('>') {
            let at = range.start + end;
            edits.push((at..at, attributes));
        }
    }

    if !unknown.elements.is_empty() {
        if let Some(close) = text[range.clone()].rfind("</") {
            let close = range.start + close;
            let line = text[..close].rfind('\n').map_or(0, |i| i + 1);
            let indent = &text[line..close];
            // On a line of its own where the end tag has one.
            let block = line > range.start && indent.trim().is_empty();
            let at = if block { line } else { close };
            let mut raw = String::new();
            for element in &unknown.elements {
                if block {
                    raw.push_str(&format!("{indent}    {}\n", element.xml));
                } else {
                    raw.push_str(&element.xml);
                }
            }
            edits.push((at..at, raw));
        }
    }

    for inner in &unknown.inside {
        let same: Vec<Node> = elements(node).filter(|n| n.has_tag_name(inner.tag.as_str())).collect();
        let fits = |n: &Node| n.attribute("classname") == inner.class.as_deref();
        // Where it was, as long as none came or went - a new name does not
        // matter then. Otherwise the one that is still called the same, if it
        // is one; a guess would give one stiffener the data of another.
        let place = same.get(inner.index).filter(|n| same.len() == inner.count && fits(n));
        let target = place.or_else(|| {
            let mut named =
                same.iter().filter(|n| fits(n) && n.attribute("name") == inner.name.as_deref());
            let first = named.next();
            first.filter(|_| named.next().is_none() && inner.name.is_some())
        });
        if let Some(target) = target {
            collect(*target, text, &inner.unknown, edits);
        }
    }
}
