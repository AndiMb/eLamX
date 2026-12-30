//! What a file holds and this crate does not know is still in it after
//! reading and writing - in every element, also by way of the JSON the
//! interface holds - and what eLamX 3.3.0 writes is known in full.

#[path = "common/random_project.rs"]
mod random;

use elamx_core::optimization::Constraint;
use elamx_core::project::{read_elamx, write_elamx, ImportNotice, Project, Unknown};
use random::{full_project, project};
use roxmltree::{Document, Node};
use std::collections::BTreeMap;

fn golden(name: &str) -> String {
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every attribute and every text by its path. Elements of one tag are
/// counted, so their order among each other matters and that between
/// different tags does not.
fn values(xml: &str) -> BTreeMap<String, String> {
    fn collect(node: Node, path: &str, into: &mut BTreeMap<String, String>) {
        for a in node.attributes() {
            let name = a.namespace().map_or(a.name().to_string(), |n| format!("{{{n}}}{}", a.name()));
            into.insert(format!("{path}@{name}"), a.value().to_string());
        }
        let text: String =
            node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect();
        into.insert(path.to_string(), text.trim().to_string());
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for child in node.children().filter(|n| n.is_element()) {
            let tag = child.tag_name().name();
            let n = counts.entry(tag).or_default();
            collect(child, &format!("{path}/{tag}[{n}]"), into);
            *n += 1;
        }
    }
    let document = Document::parse(xml).unwrap_or_else(|e| panic!("{e}\n{xml}"));
    let mut all = BTreeMap::new();
    collect(document.root_element(), "", &mut all);
    all
}

fn assert_same(before: &str, after: &str, what: &str) {
    let (before, after) = (values(before), values(after));
    let lost: Vec<_> = before.iter().filter(|(k, v)| after.get(*k) != Some(v)).take(10).collect();
    let new: Vec<_> = after.keys().filter(|k| !before.contains_key(*k)).take(10).collect();
    assert!(lost.is_empty() && new.is_empty(), "{what}\nverloren oder anders: {lost:?}\nneu: {new:?}");
}

/// Reading, the way through JSON, writing.
fn resave(xml: &str) -> (Project, String) {
    let read = read_elamx(xml).unwrap();
    let json = serde_json::to_string(&read).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&back).unwrap(), json);
    let written = write_elamx(&back);
    assert_eq!(write_elamx(&read), written);
    (read, written)
}

/// An attribute and an element nobody knows in every single element.
fn invent(xml: &str) -> String {
    let document = Document::parse(xml).unwrap();
    let mut places: Vec<(usize, String)> = Vec::new();
    for (i, node) in document.descendants().filter(|n| n.is_element()).enumerate() {
        if node.ancestors().any(|n| n.has_tag_name("webExtension")) {
            continue;
        }
        let range = node.range();
        let text = &xml[range.clone()];
        let tag_end = range.start + text.find('>').unwrap();
        let element = format!("<erfunden nr=\"{i}\"><tief>a &lt; {i}</tief></erfunden>");
        let attribute = format!(" erfunden=\"&quot;{i}&gt;&amp;\" f:eigen=\"{i}\" xmlns:f=\"urn:f\"");
        if xml[..tag_end].ends_with('/') {
            places.push((tag_end - 1, attribute));
            // No place for a child without rewriting the element.
            continue;
        }
        places.push((tag_end, attribute));
        places.push((range.start + text.rfind("</").unwrap(), element));
    }
    places.sort_by_key(|p| std::cmp::Reverse(p.0));
    let mut out = xml.to_string();
    for (at, text) in places {
        out.insert_str(at, &text);
    }
    out
}

/// Written by eLamX 3.3.0 (`ResaveProject.java`): every module, every optional
/// field, nothing at its default.
#[test]
fn everything_elamx_writes_is_known_and_written_back() {
    let xml = golden("java/all_fields_java.elamx");
    for field in ["ansatz", "stiffenerLoad", "keepHygrothermalConstant", "Stiffener", "springIn", "sandwiches"] {
        assert!(xml.contains(&format!("<{field}")), "{field}");
    }
    let (read, written) = resave(&xml);
    assert_eq!(read.import_notices, []);
    assert!(read.unknown.is_empty(), "{:?}", read.unknown);
    // Up to 3.2 eLamX dropped the stiffeners of a constraint.
    let constraints = read.optimizations.iter().flat_map(|o| &o.input.constraints);
    let stiffened = constraints.filter(|c| match c {
        Constraint::Buckling { input, .. } => !input.stiffeners.is_empty(),
        Constraint::Deformation { input, .. } => !input.stiffeners.is_empty(),
        _ => false,
    });
    assert_eq!(stiffened.count(), 2);
    for l in &read.laminates {
        assert!(l.unsupported_modules.is_empty());
        assert!(l.calculations.iter().all(|c| c.keep_hygrothermal_constant && c.unknown.is_empty()));
        for l in &l.last_ply_failures {
            assert!(l.input.keep_hygrothermal_constant && l.unknown.is_empty());
        }
        for b in &l.bucklings {
            assert!(b.input.stiffeners_carry_load && b.unknown.is_empty());
        }
    }
    assert_same(&xml, &written, "alle Felder aus Java");
}

#[test]
fn an_invented_field_survives_in_every_element() {
    let mut files: Vec<(String, String)> = vec![
        ("Java".into(), golden("java/all_fields_java.elamx")),
        // Written once, for the spelling of the numbers.
        ("Referenz".into(), write_elamx(&read_elamx(&golden("reference.elamx")).unwrap())),
        ("alle Felder".into(), write_elamx(&full_project(7))),
    ];
    files.extend((0..40).map(|seed| (format!("Zufall {seed}"), write_elamx(&project(seed)))));
    let mut tags = std::collections::BTreeSet::new();
    for (name, xml) in &files {
        let source = invent(xml);
        for node in Document::parse(xml).unwrap().descendants().filter(|n| n.is_element()) {
            tags.insert(node.tag_name().name().to_string());
        }
        let (read, written) = resave(&source);
        assert_same(&source, &written, name);
        // And nothing piles up on the second round.
        assert_eq!(resave(&written).1, written, "{name}");
        // Told once per kind of element, not once per element.
        let kept: Vec<_> = read
            .import_notices
            .iter()
            .filter(|n| matches!(n, ImportNotice::KeptElement { .. }))
            .map(|n| format!("{n:?}"))
            .collect();
        let distinct: std::collections::BTreeSet<_> = kept.iter().collect();
        assert_eq!(distinct.len(), kept.len());
        assert!(!kept.is_empty());
        // The numbers are read as before.
        let plain = read_elamx(xml).unwrap();
        assert_eq!(plain.laminates.len(), read.laminates.len());
        assert_eq!(
            serde_json::to_string(&plain.materials).unwrap(),
            serde_json::to_string(&read.materials).unwrap(),
            "{name}"
        );
    }
    for tag in [
        "elamx", "laminates", "laminate", "layer", "materials", "material", "fibres", "fibre",
        "matrices", "matrix", "calculation", "buckling", "deformation", "vibration",
        "lastplyfailure", "pressurevessel", "tube", "springIn", "cutout", "optimizations", "optimization", "coupontests", "coupontest",
        "Stiffener", "minimalReserverFactorCalculator", "CutoutGeometry", "pointload", "thickness",
        "sandwiches", "sandwich",
    ] {
        assert!(tags.contains(tag), "{tag} kommt in keiner Datei vor");
    }
}

/// The interface edits the project between reading and writing.
#[test]
fn what_is_kept_follows_the_element_it_belongs_to() {
    let xml = invent(&write_elamx(&full_project(3)));
    let read = read_elamx(&xml).unwrap();
    let stiffeners = |xml: &str| -> Vec<(String, Option<String>)> {
        let document = Document::parse(xml).unwrap();
        let buckling = document.descendants().find(|n| n.has_tag_name("buckling")).unwrap();
        buckling
            .children()
            .filter(|n| n.has_tag_name("Stiffener"))
            .map(|n| {
                (n.attribute("name").unwrap().to_string(), n.attribute("erfunden").map(String::from))
            })
            .collect()
    };
    let before = stiffeners(&write_elamx(&read));
    assert_eq!(before.len(), 2);
    assert!(before.iter().all(|s| s.1.is_some()));

    // A new name, the same places.
    let mut renamed = read.clone();
    renamed.laminates[0].bucklings[0].input.stiffeners[0].name = "Umbenannt".into();
    let after = stiffeners(&write_elamx(&renamed));
    assert_eq!(after[0], ("Umbenannt".to_string(), before[0].1.clone()));
    assert_eq!(after[1], before[1]);

    // The first one gone: the second keeps its own, by its name.
    let mut fewer = read.clone();
    let list = &mut fewer.laminates[0].bucklings[0].input.stiffeners;
    list[1].name = "Eindeutig".into();
    let xml = write_elamx(&fewer);
    let mut fewer = read_elamx(&xml).unwrap();
    fewer.laminates[0].bucklings[0].input.stiffeners.remove(0);
    assert_eq!(stiffeners(&write_elamx(&fewer)), [("Eindeutig".to_string(), before[1].1.clone())]);

    // Something deleted takes its own along, and leaves the rest alone.
    let mut gone = read.clone();
    let id = gone.laminates[0].laminate.layers.remove(0).id;
    assert!(gone.unknown.keys().any(|k| k.ends_with(&id)));
    let written = write_elamx(&gone);
    assert!(!written.contains(&id));
    assert_eq!(read_elamx(&written).unwrap().unknown.len(), read.unknown.len() - 1);
}

/// The JSON comes from outside: nonsense in it must not spoil the file.
#[test]
fn nonsense_in_what_is_kept_does_not_spoil_the_file() {
    let mut p = full_project(5);
    let unknown: Unknown = serde_json::from_str(
        r#"{"attributes":[{"name":"a b","value":"x"},{"name":"","value":"x"},{"name":"p:q","value":"x"},
            {"name":"xmlns","value":"urn:x"},{"name":"name","value":"überschrieben"},{"name":"gut","value":"<\"&"},
            {"name":"gut","value":"zweimal"}]}"#,
    )
    .unwrap();
    for key in ["elamx", "laminates", "materials"] {
        p.unknown.insert(key.into(), unknown.clone());
    }
    p.laminates[0].bucklings[0].unknown = unknown.clone();
    p.laminates[0].cutouts[0].unknown = unknown;
    let written = write_elamx(&p);
    let document = Document::parse(&written).unwrap();
    let buckling = document.descendants().find(|n| n.has_tag_name("buckling")).unwrap();
    assert_eq!(buckling.attribute("gut"), Some("<\"&"));
    assert_ne!(buckling.attribute("name"), Some("überschrieben"));
    assert!(read_elamx(&written).is_ok());
}

/// Exact text, second occurrences, and decoration.
#[test]
fn texts_and_repetitions_stay_as_they_are() {
    let xml = golden("java/all_fields_java.elamx");
    let source = xml
        .replacen("</material>", "<revision>007</revision><revision>8</revision><menge>1e3</menge></material>", 1)
        .replacen("CutoutGeometry ", "CutoutGeometry x=\"1\" ", 1)
        .replacen("</buckling>", "<length>1.0</length></buckling>", 1);
    assert_ne!(source, xml);
    let (_, written) = resave(&source);
    assert_same(&source, &written, "Texte");
}
