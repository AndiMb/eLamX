//! Every entry point against damaged and extreme requests: an answer or an
//! error, never a panic (which would take the browser's worker with it), never
//! an endless calculation, and no answer whose main number is missing.

use super::*;
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

type Entry = fn(&str) -> Result<String, String>;

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

fn laminate() -> Value {
    let layer = |i: usize, angle: f64| {
        json!({"id": format!("l{i}"), "name": "p", "angle": angle, "thickness": 0.125, "material_id": "mat",
               "criterion_id": "puck", "extra_criteria": ["max_stress"]})
    };
    json!({"id": "lam", "name": "x", "layers": [layer(0, 0.0), layer(1, 45.0), layer(2, 90.0)],
           "symmetric": true, "with_middle_layer": false, "invert_z": false, "offset": 0.0})
}

fn material() -> Value {
    json!({"id": "mat", "name": "UD", "e_par": 141000.0, "e_nor": 9340.0, "nue12": 0.35, "g": 4500.0, "g13": 4500.0,
           "g23": 3000.0, "rho": 1.7e-9, "alpha_t_par": -3e-7, "alpha_t_nor": 3e-5, "beta_par": 0.0, "beta_nor": 1e-3,
           "r_par_ten": 2000.0, "r_par_com": 1200.0, "r_nor_ten": 50.0, "r_nor_com": 150.0, "r_shear": 70.0,
           "additional_values": {"puck.p_spd": 0.3, "puck.p_spz": 0.35, "puck.a0": 0.5, "puck.lambda_min": 0.5}})
}

fn loads(n_x: f64) -> Value {
    json!({"n_x": n_x, "n_y": 5.0, "n_xy": 20.0, "m_x": 1.0, "m_y": 0.0, "m_xy": 0.0, "delta_t": -50.0, "delta_h": 0.1,
           "nt_x": 0.0, "nt_y": 0.0, "nt_xy": 0.0, "mt_x": 0.0, "mt_y": 0.0, "mt_xy": 0.0})
}

fn plate(more: Value) -> Value {
    let mut plate = json!({"length": 400.0, "width": 300.0, "bc_x": "SS", "bc_y": "CC", "m": 4, "n": 5,
        "d_matrix": "standard", "ansatz": "legendre",
        "stiffeners": [{"name": "s", "direction": "x", "position": 100.0, "profile": "i_profile",
                        "w1": 30.0, "t1": 3.0, "e": 70000.0, "g": 27000.0, "rho": 2.7e-9}]});
    plate.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    plate
}

macro_rules! detail {
    ($call:ident) => {
        |json| elamx_core::detail::requests::$call(json).map_err(|e| e.to_string())
    };
}

/// Name, entry point, a valid request and the numbers every answer must have.
fn entries() -> Vec<(&'static str, Entry, Value, &'static [&'static str])> {
    let of = |input: Value| json!({"laminate": laminate(), "materials": {"mat": material()}, "input": input});
    let strains = json!({"epsilon_x": 0.0, "epsilon_y": 0.0, "gamma_xy": 0.0, "kappa_x": 0.0, "kappa_y": 0.0, "kappa_xy": 0.0});
    let surface = json!([{"kind": "Surface", "name": "q", "force": 0.01}, {"kind": "Point", "name": "F", "x": 150.0, "y": 100.0, "force": 5.0}]);
    let hole = |n_x: f64| json!({"geometry": {"shape": "circular", "a": 6.0}, "n_x": n_x, "n_y": 0.0, "n_xy": 0.0, "m_x": 0.0,
        "m_y": 0.0, "m_xy": 0.0, "values": 20, "notch": {"strength0": 500.0, "method": "psc", "distance": 1.0, "width": 40.0}});
    let search = |optimizer: &str| {
        json!({"materials": {"mat": material()}, "optimizer": optimizer, "budget": 300,
               "genetic": {"parents": 6, "children": 6, "mutation_probability": 0.3, "shift_probability": 0.2,
                           "max_generations": 5, "restart_after_unchanged": 3, "delta_max_layers": 0, "seed": 1},
               "input": {"material_id": "mat", "criterion_id": "max_stress", "thickness": 0.25, "angles": [0.0, 90.0, 45.0],
                         "symmetric": true, "max_layers": 12, "n_candidates": 2,
                         "constraints": [
                            {"kind": "clt", "loads": loads(150.0), "strains": strains, "use_strain": [false, false, false, false, false, false]},
                            {"kind": "buckling", "input": plate(json!({"n_x": -2.0, "n_y": 0.0, "n_xy": 0.0}))}]}})
    };
    vec![
        ("clt", compute_clt_impl as Entry, json!({"laminate": laminate(), "materials": {"mat": material()}, "loads": loads(100.0),
            "strains": strains, "use_strain": [false, true, false, false, false, false], "keep_hygrothermal_constant": true}), &["/abd/0/0"]),
        ("last ply failure", compute_last_ply_failure_impl, of(json!({"loads": loads(100.0), "degradation_factor": 1e-6,
            "epsilon_crit": 0.003, "j_a": 1.0, "degrade_all_on_fibre_failure": true})), &[]),
        ("vessel", compute_pressure_vessel_impl, of(json!({"pressure": 1.0, "radius": 500.0, "radius_type": "Mean"})), &[]),
        ("buckling", compute_buckling_impl, of(plate(json!({"n_x": -1.0, "n_y": 0.2, "n_xy": 0.5, "stiffeners_carry_load": true}))), &["/modes/0/shape/0/0"]),
        ("vibration", compute_vibration_impl, of(plate(json!({}))), &["/fundamental_frequency"]),
        ("deformation", compute_deformation_impl, of(plate(json!({"loads": surface, "max_displacement_z": 5.0}))), &["/max_deflection", "/coefficients/0/0"]),
        ("notch", detail!(compute_notch), of(hole(1.0)), &["/strength", "/ratio", "/kt"]),
        ("notch distance", detail!(calibrate_notch_distance), {
            let mut request = of(hole(1.0));
            request["measured"] = json!(300.0);
            request
        }, &[""]),
        ("first ply failure", detail!(compute_first_ply_failure_stress),
            json!({"laminate": laminate(), "materials": {"mat": material()}, "compression": false}), &[""]),
        ("bolted joint", detail!(compute_bolted_joint), of(json!({"load": 5000.0, "bolts": 3, "diameter": 6.0, "shear_planes": 1,
            "pitch_width": 30.0, "pitch_length": 30.0, "edge_distance": 20.0, "bolt_e": 110000.0, "fastener": "metal_bolted",
            "partner": {"kind": "plate", "e": 70000.0, "t": 3.0}, "relief_c": 0.3, "allow_tension": 400.0, "allow_bearing": 500.0,
            "allow_shearout": 80.0, "allow_bolt_shear": 600.0})), &["/critical/reserve_factor"]),
        ("bonded joint", detail!(compute_bonded_joint), of(json!({"joint_type": "single", "load": 100.0, "overlap": 25.0,
            "bond_thickness": 0.2, "adhesive_e": 2800.0, "adhesive_g": 1000.0, "allow_shear": 40.0, "allow_peel": 50.0})),
            &["/max_shear", "/max_peel"]),
        ("strength", detail!(compute_strength), of(json!({"loads": loads(100.0), "use_strain": [false, false, false, false, false, false], "keep_hygrothermal_constant": true})),
            // A factor that cannot be determined is explained by its note.
            &["/strains/epsilon_x", "/critical/level"]),
        ("load cases", detail!(compute_load_cases), json!({"laminate": laminate(), "materials": {"mat": material()},
            "cases": [{"loads": loads(100.0)}, {"loads": loads(-50.0), "transverse": {"q_x": 5.0, "q_y": 1.0}}]}),
            &["/cases/0/unloaded"]),
        ("interlaminar shear", detail!(compute_interlaminar_shear), of(json!({"q_x": 5.0, "q_y": -2.0})), &["/plies/0/tau_xz/extreme"]),
        ("corner", detail!(compute_corner_unfolding), of(json!({"model": {"model": "simple_radford"}, "angle": 90.0, "radius": 5.0,
            "alphat_thick": 3e-5, "base_temp": 20.0, "hardening_temp": 180.0, "use_auto_calc_alphat_thick": false,
            "zero_deg_as_circum_dir": true, "opening_moment": 100.0})), &["/maximum"]),
        ("tests", detail!(compute_coupon_test), json!({"input": {"values": "137.4 139,5; 150.9 141.4 141.8 151.9", "unit": "MPa", "modified_cv": false}}),
            &["/mean", "/k_a"]),
        ("strength from tests", detail!(take_over_strength), json!({"input": {"values": "137.4 139,5; 150.9 141.4 141.8 151.9", "unit": "MPa",
            "modified_cv": false}, "material": material(), "take_over": {"strength": "r_shear", "basis": "b", "factor": 0.8,
            "test_name": "S", "id": "n", "name": "N"}}), &["/r_shear"]),
        ("ply thickness", detail!(compute_ply_thickness), json!({"input": {"areal_weight": 134.0, "content": {"given": "resin_content",
            "value": 0.35}, "fibre_density": 1.79e-9, "matrix_density": 1.3e-9}}), &["/thickness", "/phi", "/density", "/resin_content"]),
        ("tube", detail!(compute_tube), of(json!({"pressure": -0.01, "radius": 50.0, "radius_type": "Mean", "axial_force": -1000.0,
            "bending_moment": 10000.0, "torque": 5000.0, "length": 300.0})), &["/ea", "/twist"]),
        ("profile", detail!(compute_profile), of(json!({"shape": "i", "web_height": 60.0, "flange_width_top": 40.0,
            "flange_width_bottom": 30.0, "length": 500.0, "fixity": 1.0, "force_n": -1000.0, "moment_y": 1000.0,
            "moment_z": 0.0, "torque": 10.0})), &["/ea", "/ei_y", "/ei_z", "/gj", "/column_load"]),
        ("profile as stiffener", detail!(profile_to_stiffener), json!({"section": {"e": 70000.0, "g": 27000.0, "rho": 1.6e-9,
            "a": 100.0, "i_own": 5000.0, "j": 60.0, "lower": 10.0, "upper": 12.0}, "name": "s", "direction": "x",
            "position": 50.0, "side": "lower", "extent": 200.0}), &["/e", "/i"]),
        ("cutout", compute_cutout_impl, of(json!({"geometry": {"shape": "rectangular", "a": 20.0, "b": 10.0, "terms": 4},
            "n_x": 100.0, "n_y": 0.0, "n_xy": 5.0, "m_x": 1.0, "m_y": 0.0, "m_xy": 0.0, "values": 20})), &[]),
        ("spring-in", compute_spring_in_impl, of(json!({"model": {"model": "enhanced_radford", "eps_circumferential": 0.0, "eps_thickness": -0.005},
            "angle": 90.0, "radius": 5.0, "alphat_thick": 3e-5, "base_temp": 20.0, "hardening_temp": 180.0,
            "use_auto_calc_alphat_thick": false, "zero_deg_as_circum_dir": true})), &[]),
        ("body, material", compute_failure_envelope_impl, json!({"material": material(), "criterion_id": "puck", "quality": 0.3}), &[]),
        ("body, laminate", compute_laminate_envelope_impl, of(json!({"kind": "final", "alpha_steps": 8, "beta_steps": 8})), &[]),
        ("carpet", compute_carpet_plot_impl, json!({"material": material(), "value": "ex"}), &[]),
        ("ply stiffness", compute_layer_stiffness_impl, json!({"material": material(), "angle_deg": 30.0}), &[]),
        ("micromechanics", resolve_micromechanics_impl, {
            let mut made = material();
            made["micro"] = json!({"fibre_id": "f", "matrix_id": "m", "phi": 0.6, "rho_model": "rule_of_mixture", "e_par_model": "rule_of_mixture",
                "e_nor_model": "halpin_tsai", "nue12_model": "halpin_tsai", "g_model": "halpin_tsai"});
            json!({"materials": [made],
                "fibres": [{"id": "f", "name": "F", "e_par": 230000.0, "e_nor": 15000.0, "nue12": 0.2, "g": 15000.0, "g13": 0.0, "g23": 0.0,
                    "rho": 1.8e-9, "alpha_t_par": 0.0, "alpha_t_nor": 0.0, "beta_par": 0.0, "beta_nor": 0.0}],
                "matrices": [{"id": "m", "name": "M", "e": 3500.0, "nue": 0.35, "rho": 1.2e-9, "alpha": 0.0, "beta": 0.0}]})
        }, &["/0/e_par", "/0/g"]),
        ("sweep", |r| compute_angle_sweep_impl(r, 15.0), json!({"laminate": laminate(), "materials": {"mat": material()}}), &[]),
        ("sequential", searching, search("sequential"), &["/min_reserve_factor", "/thickness"]),
        ("branch and bound", searching, search("exhaustive"), &["/min_reserve_factor"]),
        ("todoroki", searching, search("todoroki"), &["/min_reserve_factor"]),
        ("genetic", searching, search("genetic"), &["/min_reserve_factor"]),
    ]
}

/// A search with a budget of a billion is allowed to take long, but it has to
/// ask regularly whether it may go on.
fn searching(request: &str) -> Result<String, String> {
    let start = Instant::now();
    optimize_impl(request, &mut |_| start.elapsed() < Duration::from_millis(100))
}

/// The paths of all values inside `value`.
fn paths(value: &Value, at: String, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => map.iter().for_each(|(k, v)| paths(v, format!("{at}/{k}"), found)),
        Value::Array(list) => list.iter().enumerate().for_each(|(i, v)| paths(v, format!("{at}/{i}"), found)),
        _ => {}
    }
    if !at.is_empty() {
        found.push(at);
    }
}

fn damage(value: &mut Value, random: &mut Random) {
    let numbers = [0.0, -1.0, 1.0, 1e-300, -1e-12, 1e-6, 1e6, 1e12, 1e160, -1e300, 1.7e308, 90.0, 1e-3];
    *value = match random.below(12) {
        0 => Value::Null,
        1 => json!("x"),
        2 => json!([]),
        3 => json!([0, 0, 0, 1, 2, 3, 100, 1000000000u64, 4294967295, u64::MAX][random.below(10)]),
        // Often a small change: those pass the checks and get into the equations.
        4..=6 => match value.as_f64() {
            Some(v) => json!(v * [-1.0, 1e-3, 1e3, 2.0][random.below(4)]),
            None => json!(true),
        },
        _ => json!(numbers[random.below(numbers.len())]),
    };
}

#[test]
fn damaged_and_extreme_requests_never_panic_hang_or_answer_without_a_number() {
    let mut random = Random(3);
    let mut faults = Vec::new();
    for (name, entry, valid, wanted) in entries() {
        let answer = entry(&valid.to_string()).unwrap_or_else(|e| panic!("{name}: the valid request fails: {e}"));
        let mut all = Vec::new();
        paths(&valid, String::new(), &mut all);
        let numbers: Vec<String> = all.iter().filter(|p| valid.pointer(p).is_some_and(Value::is_number)).cloned().collect();
        let (mut answers, mut errors) = (0, 0);
        assert!(!answer.is_empty());
        for _ in 0..if name.contains("body") || answer.len() > 200_000 { 200 } else { 500 } {
            let mut request = valid.clone();
            let mut changed = Vec::new();
            for _ in 0..1 + random.below(3) {
                // Mostly numbers: a missing or mistyped field is refused early.
                let from = if random.below(4) > 0 && !numbers.is_empty() { &numbers } else { &all };
                let path = &from[random.below(from.len())];
                if let Some(value) = request.pointer_mut(path) {
                    damage(value, &mut random);
                    changed.push(format!("{path} = {value}"));
                }
            }
            let text = request.to_string();
            let start = Instant::now();
            let outcome = catch_unwind(AssertUnwindSafe(|| entry(&text)));
            // The slowest answer is a tube of 4000 km radius: 4 s, on a busy
            // computer more. Its search is eLamX's, step by step.
            if start.elapsed() > Duration::from_secs(15) {
                faults.push(format!("{name}: {:?} for {changed:?}", start.elapsed()));
            }
            match outcome {
                Err(_) => faults.push(format!("{name}: panic for {changed:?}")),
                Ok(Err(message)) => {
                    errors += 1;
                    if message.trim().is_empty() {
                        faults.push(format!("{name}: an error without a word for {changed:?}"));
                    }
                }
                Ok(Ok(json)) => {
                    answers += 1;
                    let answer: Value = serde_json::from_str(&json).unwrap();
                    for path in wanted {
                        if answer.pointer(path).is_some_and(Value::is_null) {
                            faults.push(format!("{name}: no {path} for {changed:?}"));
                        }
                    }
                }
            }
        }
        println!("{name}: {answers} answers, {errors} errors");
        assert!(answers > 10 && errors > 20, "{name}: {answers} answers, {errors} errors");
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// The raw data exist for every calculation, contain the ordinary answer and
/// fill in the defaults.
#[test]
fn every_calculation_has_raw_data() {
    let methods = [
        ("clt", "compute_clt"), ("last ply failure", "compute_last_ply_failure"), ("vessel", "compute_pressure_vessel"),
        ("buckling", "compute_buckling"), ("vibration", "compute_vibration"), ("deformation", "compute_deformation"),
        ("cutout", "compute_cutout"), ("spring-in", "compute_spring_in"), ("body, material", "compute_failure_envelope"),
        ("body, laminate", "compute_laminate_envelope"), ("carpet", "compute_carpet_plot"), ("sweep", "compute_angle_sweep"),
        ("micromechanics", "resolve_micromechanics"), ("sequential", "optimize"),
        ("notch", "compute_notch"), ("bolted joint", "compute_bolted_joint"), ("bonded joint", "compute_bonded_joint"),
        ("profile", "compute_profile"), ("tube", "compute_tube"), ("tests", "compute_coupon_test"),
        ("ply thickness", "compute_ply_thickness"), ("strength", "compute_strength"),
        ("interlaminar shear", "compute_interlaminar_shear"), ("corner", "compute_corner_unfolding"),
    ];
    for (name, entry, mut request, _) in entries() {
        let Some((_, method)) = methods.iter().find(|(n, _)| *n == name) else { continue };
        if name == "sweep" {
            request["delta_angle_deg"] = json!(15.0);
        }
        let text = request.to_string();
        let raw = raw::compute_raw_impl(method, &text, r#"{"matrices": true}"#).unwrap_or_else(|e| panic!("{name}: {e}"));
        let raw: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(raw["result"], serde_json::from_str::<Value>(&entry(&text).unwrap()).unwrap(), "{name}");
        assert_eq!(raw["method"], *method);
        assert_eq!(raw["format"], "elamx-raw/1");
        let quantities = raw["quantities"].as_array().unwrap();
        assert!(quantities.len() >= 3, "{name}: {}", quantities.len());
        let mut ids: Vec<&str> = quantities.iter().map(|q| q["id"].as_str().unwrap()).collect();
        ids.sort_unstable();
        assert!(ids.windows(2).all(|w| w[0] != w[1]), "{name}: {ids:?}");
    }
    assert!(raw::compute_raw_impl("compute_nothing", "{}", "{}").is_err());
}
