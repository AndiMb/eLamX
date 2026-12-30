//! Notched strength, joints and profiles against eLamX's own classes: every
//! raw quantity, note and error of random cases. The dump program is
//! `golden/java/DumpDetails.java`; how to run it is in `golden/README.md`.

use elamx_core::detail::requests;
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::raw::Quantity;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// As a share of the largest value of the column.
const TOLERANCE: f64 = 1e-9;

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

/// One case of a dump: its lines by their first word.
struct Case<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Case<'a> {
    fn all(&self, key: &'a str) -> impl Iterator<Item = &'a str> + '_ {
        self.0.iter().filter(move |(k, _)| *k == key).map(|(_, text)| *text)
    }

    fn one(&self, key: &'a str) -> &'a str {
        self.all(key).next().unwrap_or_else(|| panic!("{key} fehlt: {:?}", self.0))
    }

    fn words(&self) -> Vec<&'a str> {
        self.one("case").split(' ').collect()
    }

    /// The input as the tags of the file, each without `prefix`.
    fn input(&self, prefix: &str) -> Map<String, Value> {
        let pairs = self.one("input").split_whitespace().map(|pair| {
            let (tag, value) = pair.split_once('=').unwrap();
            (tag.strip_prefix(prefix).unwrap_or(tag).to_string(), json!(value.parse::<f64>().unwrap()))
        });
        pairs.collect()
    }
}

fn cases(text: &str) -> Vec<Case<'_>> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        if key == "case" {
            cases.push(Case(Vec::new()));
        }
        cases.last_mut().unwrap().0.push((key, rest));
    }
    cases
}

fn golden(name: &str) -> String {
    let path = format!("{}/tests/golden/java/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// eLamX's sentences, by how they begin, and the code here.
const TEXTS: [(&str, &str); 28] = [
    ("Compression: use the strength", "compression_strength"),
    ("No load nxx", "no_load"),
    ("w/D < 3", "narrow_plate"),
    ("The edge distance is smaller than one third", "edge_by_width"),
    ("Compression: only bearing", "compression_checks"),
    ("Less than 40 %", "few_diagonal_plies"),
    ("Only this laminate and the bolt are checked, not the outer parts", "scope_double"),
    ("Only this laminate and the bolt are checked, not the second part. Check", "scope_plate"),
    ("Only this laminate and the bolt are checked, not the second part. To", "scope_single"),
    ("Unsymmetric laminate", "unsymmetric"),
    ("d/t is not", "diameter_by_thickness"),
    ("e/d < 3", "small_edge_distance"),
    ("w/d < 4", "small_pitch_width"),
    ("Compression is not calculated", "compression"),
    ("The single lap joint is only", "unsymmetric"),
    ("Elastic analysis", "elastic"),
    ("Part thicker", "thick_part"),
    ("The peel stress is not", "no_peel"),
    ("Profiles are only", "unsymmetric"),
    ("Buckling due to shear", "shear_buckling"),
    ("Flexural-torsional", "flexural_torsional"),
    ("The interaction of", "beam_column"),
    ("The strength reserve factor cannot", "missing_strength"),
    ("Warping", "warping"),
    ("b/t < 5", "thick_wall"),
    ("The measured strength must", "not_calibrated"),
    ("The first ply failure cannot", "no_failure"),
    ("There is no distance", "no_distance"),
];
const FIELDS: [(&str, &str); 8] = [
    ("allowable bolt shear stress", "allow_bolt_shear"),
    ("bearing strength", "allow_bearing"),
    ("shear-out strength", "allow_shearout"),
    ("tensile strength of the laminate", "allow_tension"),
    // The apostrophe gets lost in eLamX.
    ("Youngs modulus of the adhesive", "adhesive_e"),
    ("shear modulus of the adhesive", "adhesive_g"),
    ("allowable shear stress", "allow_shear"),
    ("allowable peel stress", "allow_peel"),
];

fn code(text: &str) -> Value {
    if let Some(list) = text.strip_prefix("Value missing: ") {
        let list = list.split('.').next().unwrap();
        let field = |name: &str| FIELDS.iter().find(|(text, _)| *text == name).unwrap_or_else(|| panic!("{name}")).1;
        return json!({"code": "missing", "fields": list.split(", ").map(field).collect::<Vec<_>>()});
    }
    let (_, code) = TEXTS.iter().find(|(start, _)| text.starts_with(start)).unwrap_or_else(|| panic!("{text}"));
    json!({"code": code})
}

/// Compares the quantities one by one and returns the largest deviation.
fn compare(quantities: &[Quantity], case: &Case, what: &str) -> f64 {
    let ids: Vec<&str> = case.all("q").map(|line| line.split(' ').next().unwrap()).collect();
    let ours: Vec<&str> = quantities.iter().map(|q| q.id.as_str()).collect();
    assert_eq!(ours, ids, "{what}");
    let mut worst = 0.0f64;
    for (line, q) in case.all("q").zip(quantities) {
        let expected: Vec<f64> = line.split(' ').skip(1).map(|w| w.parse().unwrap()).collect();
        let columns = if q.axes.len() == 2 { q.axes[1].labels.len() } else { 1 };
        let rows = q.values.len() / columns;
        // Of the curves every tenth point.
        let step = if rows > 40 { 10 } else { 1 };
        let values: Vec<f64> = q.values.chunks(columns).step_by(step).flatten().map(|v| v.0).collect();
        assert_eq!(values.len(), expected.len(), "{what} {}", q.id);
        for (i, (value, reference)) in values.iter().zip(&expected).enumerate() {
            if reference.is_nan() {
                assert!(value.is_nan(), "{what} {}: {value} statt NaN", q.id);
                continue;
            }
            let size = expected.iter().skip(i % columns).step_by(columns).filter(|v| !v.is_nan()).fold(0.0f64, |m, v| m.max(v.abs()));
            // Reserve factors have no common size.
            let size = if q.id.ends_with(".rf") { reference.abs() } else { size };
            let off = (value - reference).abs() / size.max(1e-300);
            let off = if value == reference { 0.0 } else { off };
            assert!(off <= TOLERANCE, "{what} {} [{i}]: {value} statt {reference} ({off:e})", q.id);
            worst = worst.max(off);
        }
    }
    worst
}

/// Runs one case and compares everything. Codes in `ours_only` are notes
/// eLamX does not have.
fn check(method: &str, request: Value, case: &Case, ours_only: &[&str]) -> f64 {
    let what = format!("{method} {:?}", &case.0[..case.0.len().min(4)]);
    match requests::raw(method, &request.to_string()).unwrap() {
        Err(error) => {
            assert_eq!(serde_json::to_value(&error).unwrap(), code(case.one("error")), "{what}");
            0.0
        }
        Ok((_, result, quantities)) => {
            assert!(case.all("error").next().is_none(), "{what}: Fehler erwartet");
            let result: Value = serde_json::from_str(&result).unwrap();
            let notes: Vec<Value> = result["notes"].as_array().unwrap().iter()
                .filter(|n| !ours_only.contains(&n["code"].as_str().unwrap())).cloned().collect();
            assert_eq!(notes, case.all("note").map(code).collect::<Vec<_>>(), "{what}");
            compare(&quantities, case, &what)
        }
    }
}

fn run(file: &str, method: &str, ours_only: &[&str], request: impl Fn(&Case) -> Value) {
    let text = golden(file);
    let cases = cases(&text);
    assert_eq!(cases.len(), 240);
    let calculated = cases.iter().filter(|c| c.all("error").next().is_none()).count();
    assert!(calculated >= 200, "{calculated}");
    let worst = cases.iter().map(|case| check(method, request(case), case, ours_only)).fold(0.0, f64::max);
    println!("{method}: {calculated} Fälle gerechnet, größte Abweichung {worst:e}");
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
