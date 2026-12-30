//! Notched strength, joints and profiles against eLamX's own classes: every
//! raw quantity, note and error of random cases. The dump program is
//! `golden/java/DumpDetails.java`; how to run it is in `golden/README.md`.

#[path = "common/dump.rs"]
mod dump;

use dump::{cases, code, golden, run, Case};
use elamx_core::detail::requests;
use elamx_core::model::{Laminate, Layer, Material};
use serde_json::{json, Value};
use std::collections::HashMap;

/// The four materials of `DumpDetails.material`.
fn materials() -> HashMap<String, Material> {
    let table = [
        [141_000.0, 9_340.0, 0.35, 4_500.0, 1.7e-9],
        [54_000.0, 53_000.0, 0.045, 3_500.0, 1.5e-9],
        [70_000.0, 70_000.0, 0.3, 70_000.0 / 2.6, 2.7e-9],
        [181_000.0, 10_300.0, 0.28, 7_170.0, 1.6e-9],
    ];
    let material = |(i, p): (usize, &[f64; 5])| {
        let mut m = Material::new(i.to_string(), format!("Mat{i}"), p[0], p[1], p[2], p[3], p[4]);
        if i < 3 {
            m.r_par_ten = 1500.5;
            m.r_par_com = 900.25;
            m.r_nor_ten = 41.5;
            m.r_nor_com = 186.0;
            m.r_shear = 83.0;
        }
        (i.to_string(), m)
    };
    table.iter().enumerate().map(material).collect()
}

/// `symmetric middle invert offset material:angle:thickness …`
fn laminate(id: &str, text: &str) -> Laminate {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut l = Laminate::new(id, id);
    l.symmetric = words[0] == "true";
    l.with_middle_layer = words[1] == "true";
    l.invert_z = words[2] == "true";
    l.offset = words[3].parse().unwrap();
    for (i, ply) in words[4..].iter().enumerate() {
        let p: Vec<&str> = ply.split(':').collect();
        let mut layer = Layer::new(format!("{i}"), "L", p[0], p[1].parse().unwrap(), p[2].parse().unwrap());
        layer.criterion_id = Some("max_stress".into());
        l.layers.push(layer);
    }
    l
}

fn notch_request(case: &Case) -> Value {
    let words = case.words();
    let mut notch = case.input("notch_");
    notch.insert("method".into(), json!(words[0]));
    json!({
        "laminate": laminate("l", case.one("laminate")),
        "materials": materials(),
        "input": {
            "geometry": {"shape": "circular", "a": words[1].parse::<f64>().unwrap()},
            "n_x": words[2].parse::<f64>().unwrap(), "n_y": 0.0, "n_xy": 0.0, "m_x": 0.0, "m_y": 0.0, "m_xy": 0.0,
            "values": 25, "notch": notch,
        },
    })
}

#[test]
fn notched_strength_matches_elamx() {
    run("notch_java.txt", "compute_notch", &["off_axis_peak"], notch_request);
}

#[test]
fn what_the_notched_strength_starts_from_matches_elamx() {
    let text = golden("notch_java.txt");
    let same = |ours: Result<String, elamx_core::detail::DetailError>, java: &str, what: &str| match ours {
        Ok(value) => {
            let (value, java): (f64, f64) = (value.parse().unwrap(), java.parse().unwrap_or_else(|_| panic!("{what}: {value}")));
            // Isotropic sheets have a double root, which both programs pull
            // apart by 1e-4; what that costs differs in the ninth digit.
            let isotropic = what.split(' ').skip(4).all(|ply| ply.starts_with("2:"));
            let tolerance = if isotropic { 1e-8 } else { 1e-9 };
            assert!((value / java - 1.0).abs() < tolerance, "{what}: {value} statt {java}");
        }
        Err(error) => {
            let error = serde_json::to_value(&error).unwrap();
            assert_eq!(error["code"], code(java.strip_prefix("error ").unwrap())["code"], "{what}");
        }
    };
    for case in cases(&text) {
        let mut request = notch_request(&case);
        let what = case.one("laminate");
        for line in case.all("failure") {
            let (compression, stress) = line.split_once(' ').unwrap();
            request["compression"] = json!(compression == "true");
            same(requests::compute_first_ply_failure_stress(&request.to_string()), stress, what);
        }
        let (measured, distance) = case.one("calibrated").split_once(' ').unwrap();
        request["measured"] = json!(measured.parse::<f64>().unwrap());
        same(requests::calibrate_notch_distance(&request.to_string()), distance, what);
    }
}

#[test]
fn bolted_joints_match_elamx() {
    run("bolted_joint_java.txt", "compute_bolted_joint", &[], |case| {
        let words = case.words();
        let mut input = case.input("");
        let (e, t) = (input.remove("partner_e"), input.remove("partner_t"));
        input.insert("partner".into(), match words[0] {
            "plate" => json!({"kind": "plate", "e": e, "t": t}),
            "other" => json!({"kind": "laminate", "uuid": "p"}),
            _ => json!({"kind": "same"}),
        });
        input.insert("bolts".into(), json!(words[1].parse::<usize>().unwrap()));
        input.insert("shear_planes".into(), json!(words[2].parse::<usize>().unwrap()));
        input.insert("fastener".into(), json!(words[3]));
        json!({"laminate": laminate("l", case.one("laminate")), "partner": laminate("p", case.one("partner")),
               "materials": materials(), "input": input})
    });
}

#[test]
fn bonded_joints_match_elamx() {
    run("bonded_joint_java.txt", "compute_bonded_joint", &[], |case| {
        let words = case.words();
        let mut input = case.input("");
        input.insert("joint_type".into(), json!(words[1]));
        input.insert("partner".into(), if words[0] == "same" { Value::Null } else { json!("p") });
        json!({"laminate": laminate("l", case.one("laminate")), "partner": laminate("p", case.one("partner")),
               "materials": materials(), "input": input})
    });
}

#[test]
fn profiles_match_elamx() {
    run("profile_java.txt", "compute_profile", &[], |case| {
        let words = case.words();
        let mut input = case.input("");
        input.insert("shape".into(), json!(words[1]));
        input.insert("flange".into(), if words[0] == "same" { Value::Null } else { json!("p") });
        json!({"laminate": laminate("l", case.one("laminate")), "flange": laminate("p", case.one("partner")),
               "materials": materials(), "input": input})
    });
}
