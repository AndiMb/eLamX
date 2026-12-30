//! eLamX's example files of the details: read, calculated and compared with
//! the raw data of its batch mode, and written so that nothing changes.
//! `golden/README.md` says how `examples_java.txt` is made.

use elamx_core::detail::requests;
use elamx_core::project::{read_elamx, write_elamx, Project};
use elamx_core::raw::Quantity;
use serde_json::{json, Value};
use std::collections::HashMap;

fn golden(name: &str) -> String {
    let path = format!("{}/tests/golden/java/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// The raw data of each section, `KIND | name`, by the ids.
fn sections(file: &str) -> Vec<(String, HashMap<String, Vec<f64>>)> {
    let text = golden("examples_java.txt");
    let mut lines = text.lines().skip_while(|l| *l != format!("file {file}")).skip(1).take_while(|l| !l.starts_with("file "));
    let mut sections: Vec<(String, HashMap<String, Vec<f64>>)> = Vec::new();
    let mut current = String::new();
    let number = |text: &str| text.trim().parse::<f64>().unwrap_or_else(|_| panic!("{text}"));
    for line in &mut lines {
        if let Some(title) = line.strip_prefix("section ") {
            sections.push((title.to_string(), HashMap::new()));
        } else if let Some(row) = line.strip_prefix("    ") {
            let values = &mut sections.last_mut().unwrap().1;
            values.get_mut(&current).unwrap().extend(row.split('\t').skip(1).map(number));
        } else {
            let line = line.trim_start();
            let id = line.split([' ', '\t']).next().unwrap();
            // A note is a sentence.
            if !id.contains('.') || id.ends_with('.') {
                continue;
            }
            current = id.to_string();
            let value = line.split_once(" = ").map(|(_, value)| number(value));
            sections.last_mut().unwrap().1.insert(current.clone(), value.into_iter().collect());
        }
    }
    sections
}

fn compare(quantities: &[Quantity], expected: &HashMap<String, Vec<f64>>, what: &str) {
    let mut ids: Vec<&str> = quantities.iter().map(|q| q.id.as_str()).collect();
    let mut java: Vec<&str> = expected.keys().map(String::as_str).collect();
    ids.sort_unstable();
    java.sort_unstable();
    assert_eq!(ids, java, "{what}");
    for q in quantities {
        let reference = &expected[&q.id];
        assert_eq!(q.values.len(), reference.len(), "{what} {}", q.id);
        let columns = if q.axes.len() == 2 { q.axes[1].labels.len() } else { 1 };
        // At places loaded by rounding errors only, everything is arbitrary.
        let unloaded = |i: usize| match q.id.as_str() {
            "strength.criterion" | "strength.level" => {
                let place = ["strength.rf_top", "strength.rf_mid", "strength.rf_bottom"][i % 3];
                expected[place][i / 3] > 1e10
            }
            id => id.starts_with("strength.rf") && reference[i] > 1e10 && q.values[i].0 > 1e10,
        };
        for (i, (value, java)) in q.values.iter().zip(reference).enumerate().filter(|(i, _)| !unloaded(*i)) {
            let column = reference.iter().skip(i % columns).step_by(columns).filter(|v| v.is_finite());
            let size = column.fold(0.0f64, |m, v| m.max(v.abs()));
            let same = value.0 == *java || value.0.is_nan() && java.is_nan();
            assert!(same || (value.0 - java).abs() <= 1e-9 * size, "{what} {} [{i}]: {} statt {java}", q.id, value.0);
        }
    }
}

/// Reads the file and checks that it is known in full and stays the same.
fn example(name: &str) -> (Project, Value) {
    let xml = golden(&format!("{name}example1.elamx"));
    let project = read_elamx(&xml).unwrap();
    assert_eq!(project.import_notices, [], "{name}");
    assert!(project.unsupported_sections.is_empty() && project.unknown.is_empty(), "{name}");
    assert!(project.laminates.iter().all(|l| l.unsupported_modules.is_empty()), "{name}");
    same_content(name, &xml, &write_elamx(&project));
    let json = serde_json::to_value(&project).unwrap();
    (project, json)
}

/// Every element with something in it is in both files, with the same text and
/// attributes.
fn same_content(name: &str, xml: &str, written: &str) {
    let normal = |xml: &str| {
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut lines: Vec<String> = document
            .descendants()
            // A section with nothing in it is not written.
            .filter(|n| n.is_element())
            .filter(|n| n.attributes().len() > 0 || n.children().any(|c| c.is_element()) || !n.text().unwrap_or("").trim().is_empty())
            .map(|n| {
                let mut attributes: Vec<_> = n.attributes().map(|a| format!("{}={}", a.name(), a.value())).collect();
                attributes.sort();
                let text = n.text().unwrap_or("").trim();
                let path: Vec<&str> = n.ancestors().filter(|n| n.is_element()).map(|n| n.tag_name().name()).collect();
                format!("{path:?} {attributes:?} {text}")
            })
            .collect();
        lines.sort();
        lines
    };
    let (before, after) = (normal(xml), normal(written));
    let lost: Vec<_> = before.iter().filter(|l| !after.contains(l)).collect();
    let new: Vec<_> = after.iter().filter(|l| !before.contains(l)).collect();
    assert!(lost.is_empty() && new.is_empty() && before.len() == after.len(), "{name}: verloren {lost:?}, neu {new:?}");
}

/// Files eLamX wrote, one for each thing that makes a file version 2 and two that
/// stay 1: read and written here they are of the same version and hold the same.
#[test]
fn elamx_files_keep_their_version() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/java/version");
    let mut versions = [0, 0];
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let xml = std::fs::read_to_string(&path).unwrap();
        let project = read_elamx(&xml).unwrap_or_else(|e| panic!("{name}: {e}"));
        let version = if ["ohne.elamx", "coupontests.elamx"].contains(&name.as_str()) { "1" } else { "2" };
        assert_eq!(project.version, version, "{name}");
        assert_eq!(project.import_notices, [], "{name}");
        // Decided by the content: what the file said does not matter.
        let written = write_elamx(&Project { version: "1".into(), ..project });
        same_content(&name, &xml, &written);
        versions[usize::from(version == "2")] += 1;
    }
    assert_eq!(versions, [2, 14]);
}

/// Every analysis of the kind `list`, with the request the interface makes.
fn check(name: &str, list: &str, kind: &str, method: &str, second: &str) {
    let (project, json) = example(name);
    let materials: HashMap<&str, _> = project.materials.iter().map(|m| (m.id.as_str(), m)).collect();
    let expected: Vec<_> = sections(name).into_iter().filter(|(title, _)| title.starts_with(kind)).collect();
    let mut count = 0;
    for laminate in json["laminates"].as_array().unwrap() {
        for analysis in laminate[list].as_array().unwrap() {
            let (title, reference) = &expected[count];
            assert_eq!(*title, format!("{kind} | {}", analysis["name"].as_str().unwrap()));
            let input = &analysis["input"];
            let uuid = input["partner"]["uuid"].as_str().or(input["partner"].as_str()).or(input["flange"].as_str());
            let other = uuid.map(|uuid| project.laminates.iter().find(|l| l.laminate.id == uuid).unwrap());
            let request = json!({"laminate": laminate["laminate"], second: other.map(|l| &l.laminate),
                                 "materials": materials, "input": input});
            let (_, _, quantities) = requests::raw(method, &request.to_string()).unwrap().unwrap();
            compare(&quantities, reference, title);
            count += 1;
        }
    }
    assert_eq!(count, expected.len());
    assert!(count > 0);
}

/// Strength and shear of the calculations and the unfolding of the corners.
#[test]
fn the_strength_example() {
    let (project, json) = example("strength");
    let materials: HashMap<&str, _> = project.materials.iter().map(|m| (m.id.as_str(), m)).collect();
    let mut expected = sections("strength").into_iter();
    let mut compare_with = |laminate: &Value, method: &str, input: &Value, kind: &str, name: &Value| {
        let (title, reference) = expected.next().unwrap();
        assert_eq!(title, format!("{kind} | {}", name.as_str().unwrap()));
        let request = json!({"laminate": laminate["laminate"], "materials": materials, "input": input});
        let (_, _, quantities) = requests::raw(method, &request.to_string()).unwrap().unwrap();
        compare(&quantities, &reference, &title);
    };
    for laminate in json["laminates"].as_array().unwrap() {
        for calculation in laminate["calculations"].as_array().unwrap() {
            compare_with(laminate, "compute_strength", calculation, "STRENGTH", &calculation["name"]);
            if let Some(forces) = calculation.get("transverse") {
                compare_with(laminate, "compute_interlaminar_shear", forces, "INTERLAMINAR SHEAR", &calculation["name"]);
            }
        }
        for corner in laminate["spring_ins"].as_array().unwrap() {
            compare_with(laminate, "compute_corner_unfolding", &corner["input"], "CORNER UNFOLDING", &corner["name"]);
        }
    }
    assert!(expected.next().is_none());
}

#[test]
fn the_tube_example() {
    check("tube", "pressure_vessels", "TUBE", "compute_tube", "unused");
}

#[test]
fn the_notch_example() {
    check("notch", "cutouts", "NOTCHED STRENGTH", "compute_notch", "unused");
}

#[test]
fn the_bolted_joint_example() {
    check("boltedjoint", "bolted_joints", "BOLTED JOINT", "compute_bolted_joint", "partner");
}

#[test]
fn the_bonded_joint_example() {
    check("bondedjoint", "bonded_joints", "BONDED JOINT", "compute_bonded_joint", "partner");
}

#[test]
fn the_profile_example() {
    check("profile", "profiles", "PROFILE", "compute_profile", "flange");
}

/// The tests belong to the project, not to a laminate; and one material has
/// its strength from them.
#[test]
fn the_coupon_test_example() {
    let (project, json) = example("coupon");
    let expected: Vec<_> = sections("coupon").into_iter().filter(|(title, _)| title.starts_with("TEST DATA")).collect();
    assert_eq!(expected.len(), 2);
    assert_eq!(project.coupon_tests.len(), 2);
    for (test, (title, reference)) in json["coupon_tests"].as_array().unwrap().iter().zip(&expected) {
        assert_eq!(*title, format!("TEST DATA EVALUATION | {}", test["name"].as_str().unwrap()));
        let (_, _, quantities) = requests::raw("compute_coupon_test", &json!({"input": test["input"]}).to_string()).unwrap().unwrap();
        compare(&quantities, reference, title);
    }
    // The same take-over here gives the same material as in eLamX.
    let reduced = project.materials.iter().find(|m| !m.origins.is_empty()).unwrap();
    let take = json!({"strength": "r_shear", "basis": "b", "factor": 0.8, "test_name": "Shear test", "id": reduced.id, "name": reduced.name});
    let request = json!({"input": json["coupon_tests"][0]["input"], "material": reduced, "take_over": take});
    let ours: Value = serde_json::from_str(&requests::take_over_strength(&request.to_string()).unwrap()).unwrap();
    assert_eq!(ours["origins"][0]["source"], reduced.origins[0].source);
    assert_eq!(ours["origins"][0]["basis"], reduced.origins[0].basis);
    let strength = ours["r_shear"].as_f64().unwrap();
    assert!((strength / reduced.r_shear - 1.0).abs() < 1e-12, "{strength} statt {}", reduced.r_shear);
}

/// eLamX marks a list that was typed and cannot be read; both programs leave
/// it alone and write the same.
#[test]
fn typed_coupon_tests_go_both_ways() {
    let file = golden("coupon_typed_java.elamx");
    let project = read_elamx(&file).unwrap();
    let values: Vec<_> = project.coupon_tests.iter().map(|test| test.input.values.as_str()).collect();
    assert_eq!(values, ["137.4120 139.5030 150.8910", "4.812 5.133 4.950", "1,5 x"]);
    let evaluate = |i: usize| requests::compute_coupon_test(&json!({"input": project.coupon_tests[i].input}).to_string());
    let mean = serde_json::from_str::<Value>(&evaluate(0).unwrap()).unwrap()["mean"].as_f64().unwrap();
    assert!((mean - 427.806 / 3.0).abs() < 1e-10);
    assert!(evaluate(1).is_err() && evaluate(2).is_err());
    let list = |text: &str| -> Vec<(bool, String)> {
        let tests = text.split("<coupontest ").skip(1);
        tests.map(|t| (t.contains("astyped=\"true\""), t.split_once("<values>").unwrap().1.split_once("</values>").unwrap().0.to_string())).collect()
    };
    assert_eq!(list(&write_elamx(&project)), list(&file));
}
