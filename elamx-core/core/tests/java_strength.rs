//! Strength with several criteria and load levels, shear between the plies and
//! unfolding of corners and tubes against eLamX's own classes, like `java_details.rs`.
//! The dump program is `golden/java/DumpStrength.java`, for tubes `DumpTube.java`,
//! for failure bodies `DumpBody.java`.

#[path = "common/dump.rs"]
mod dump;

use dump::{run, Case};
use elamx_core::model::{Laminate, Layer, Material, R13, R23, R33T};
use elamx_core::project::naming::criterion_from_java;
use serde_json::{json, Value};
use std::collections::HashMap;

/// The four materials of `DumpStrength.material`.
fn materials() -> HashMap<String, Material> {
    let table = [
        [141_000.0, 9_340.0, 0.35, 4_500.0, 1.7e-9, 4500.0, 3000.0],
        [181_000.0, 10_300.0, 0.28, 7_170.0, 1.6e-9, 7170.0, 3433.0],
        [54_000.0, 53_000.0, 0.045, 3_500.0, 1.5e-9, 2900.0, 2700.0],
        [140_000.0, 9_000.0, 0.3, 4_600.0, 1.5e-9, 0.0, 0.0],
    ];
    let material = |(i, p): (usize, &[f64; 7])| {
        let mut m = Material::new(i.to_string(), format!("Mat{i}"), p[0], p[1], p[2], p[3], p[4]);
        m.g13 = p[5];
        m.g23 = p[6];
        m.alpha_t_par = -3.0e-7;
        m.alpha_t_nor = if i == 2 { 3.0e-6 } else { 3.0e-5 };
        m.beta_nor = 1.0e-3;
        m.r_par_ten = 1500.5;
        m.r_par_com = 900.25;
        m.r_nor_ten = if i == 2 { 600.0 } else { 41.5 };
        m.r_nor_com = if i == 2 { 500.0 } else { 186.0 };
        m.r_shear = 83.0;
        for (key, value) in [("puck.p_spd", 0.27), ("puck.p_spz", 0.3), ("puck.a0", 0.5), ("puck.lambda_min", 0.5)] {
            m.additional_values.insert(key.to_string(), value);
        }
        m.additional_values.insert(elamx_core::failure::F12_STAR.to_string(), -0.5);
        if i < 3 {
            let i = i as f64;
            for (key, value) in [(R13, 90.0 - 10.0 * i), (R23, 40.0 + 7.0 * i), (R33T, 45.0 - 5.0 * i)] {
                m.additional_values.insert(key.to_string(), value);
            }
        }
        (i.to_string(), m)
    };
    table.iter().enumerate().map(material).collect()
}

/// `symmetric middle invert offset material:angle:thickness:criterion:level:criterion2:level2 …`
fn laminate(text: &str) -> Laminate {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut l = Laminate::new("l", "l");
    l.symmetric = words[0] == "true";
    l.with_middle_layer = words[1] == "true";
    l.invert_z = words[2] == "true";
    l.offset = words[3].parse().unwrap();
    for (i, ply) in words[4..].iter().enumerate() {
        let p: Vec<&str> = ply.split(':').collect();
        let number = |i: usize| p[i].parse::<f64>().unwrap();
        let mut layer = Layer::new(format!("{i}"), "L", p[0], number(1), number(2));
        layer.criterion_id = Some(criterion_from_java(p[3]).unwrap().to_string());
        layer.criterion_level = number(4);
        if p[5] != "-" {
            layer.extra_criteria = vec![criterion_from_java(p[5]).unwrap().to_string()];
            layer.extra_levels = vec![number(6)];
        }
        l.layers.push(layer);
    }
    l
}

fn request(case: &Case, input: Value) -> Value {
    json!({"laminate": laminate(case.one("laminate")), "materials": materials(), "input": input})
}

#[test]
fn strength_matches_elamx() {
    run("strength_java.txt", "compute_strength", |case| {
        let words = case.words();
        let number = |i: usize| words[i].parse::<f64>().unwrap();
        let (mut loads, mut strains) = (json!({"delta_t": number(1), "delta_h": number(2)}), json!({}));
        let names = ["n_x", "n_y", "n_xy", "m_x", "m_y", "m_xy"];
        let strain_names = ["epsilon_x", "epsilon_y", "gamma_xy", "kappa_x", "kappa_y", "kappa_xy"];
        let use_strain: Vec<bool> = (0..6).map(|k| words[3 + 2 * k] == "strain").collect();
        for k in 0..6 {
            loads[names[k]] = json!(if use_strain[k] { 0.0 } else { number(4 + 2 * k) });
            strains[strain_names[k]] = json!(if use_strain[k] { number(4 + 2 * k) } else { 0.0 });
        }
        for name in ["nt_x", "nt_y", "nt_xy", "mt_x", "mt_y", "mt_xy"] {
            loads[name] = json!(0.0);
        }
        request(case, json!({"loads": loads, "strains": strains, "use_strain": use_strain, "keep_hygrothermal_constant": words[0] == "true"}))
    });
}

#[test]
fn tubes_match_elamx() {
    run("tube_java.txt", "compute_tube", |case| {
        let words = case.words();
        let mut input = case.input("");
        input.insert("pressure".into(), json!(words[0].parse::<f64>().unwrap()));
        input.insert("radius".into(), json!(words[1].parse::<f64>().unwrap()));
        input.insert("radius_type".into(), json!(match words[2] { "1" => "Inner", "2" => "Mean", _ => "Outer" }));
        input.insert("end_caps".into(), json!(words[3] == "true"));
        request(case, Value::Object(input))
    });
}

#[test]
fn interlaminar_shear_matches_elamx() {
    run("interlaminar_java.txt", "compute_interlaminar_shear", |case| {
        let words = case.words();
        request(case, json!({"q_x": words[0].parse::<f64>().unwrap(), "q_y": words[1].parse::<f64>().unwrap()}))
    });
}

#[test]
fn corner_unfolding_matches_elamx() {
    run("corner_java.txt", "compute_corner_unfolding", |case| {
        let words = case.words();
        let mut input = serde_json::to_value(elamx_core::spring_in::SpringInInput::default()).unwrap();
        input["radius"] = json!(words[0].parse::<f64>().unwrap());
        input["opening_moment"] = json!(words[1].parse::<f64>().unwrap());
        input["zero_deg_as_circum_dir"] = json!(words[2] == "true");
        request(case, input)
    });
}

#[test]
fn tests_match_elamx() {
    run("coupon_java.txt", "compute_coupon_test", |case| {
        json!({"input": {"values": case.one("values"), "unit": "MPa", "modified_cv": case.one("case") == "true", "decimal": "point"}})
    });
}

#[test]
fn ply_thicknesses_match_elamx() {
    run("ply_java.txt", "compute_ply_thickness", |case| {
        let words = case.words();
        let number = |i: usize| words[i].parse::<f64>().unwrap();
        json!({"input": {"areal_weight": number(0), "content": {"given": words[1], "value": number(2)},
                         "fibre_density": number(3), "matrix_density": number(4)}})
    });
}

/// First ply failure counts the load levels, final failure goes by the actual
/// load, both with the second criterion.
#[test]
fn failure_bodies_with_load_levels_match_elamx() {
    use elamx_core::failure::{default_criterion_registry, laminate_envelope, LaminateEnvelopeInput, LaminateFailureKind};
    let (registry, materials) = (default_criterion_registry(), materials());
    let (mut points, mut other_ply) = (0, 0);
    let mut wrong = Vec::new();
    for case in dump::cases(include_str!("golden/java/body_java.txt")) {
        let laminate = laminate(case.one("laminate"));
        for body in case.all("body") {
            let mut words = body.split(' ');
            let kind = if words.next() == Some("0") { LaminateFailureKind::FirstPly } else { LaminateFailureKind::Final };
            let input = LaminateEnvelopeInput { kind, alpha_steps: 4, beta_steps: 4 };
            let got = laminate_envelope(&laminate, &materials, &registry, &input).unwrap();
            let expected: Vec<&str> = words.collect();
            assert_eq!(got.points.iter().flatten().count(), expected.len());
            for (point, expected) in got.points.iter().flatten().zip(expected) {
                let (factor, ply) = expected.split_once(',').unwrap();
                let (factor, ply): (f64, usize) = (factor.parse().unwrap(), ply.parse().unwrap());
                let length = point.load.unwrap().iter().map(|v| v * v).sum::<f64>().sqrt();
                points += 1;
                other_ply += usize::from(point.layer != Some(ply));
                if (length - factor).abs() > 1e-9 * factor {
                    wrong.push(format!("case {} {kind:?}: Java {factor}, here {length}", case.one("case")));
                }
            }
        }
    }
    assert_eq!(points, 80 * 2 * 25);
    assert!(wrong.is_empty(), "{} of {points}:\n{}", wrong.len(), wrong[..wrong.len().min(5)].join("\n"));
    // Plies that fail together to the last digits: which is named is chance.
    println!("{other_ply} of {points} points name another ply");
    assert!(other_ply * 10 < points, "{other_ply} of {points} points name another ply");
}
