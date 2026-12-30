//! Textbook values, limits and equilibrium of the strength with load levels,
//! the shear between the plies and the unfolding of corners. The comparison
//! with eLamX is in `tests/java_strength.rs`.

use super::corner::{self, CornerResult};
use super::interlaminar::{self, InterlaminarResult, TransverseForces};
use super::strength::{self, LoadCase, StrengthResult};
use super::{DetailError, DetailNote};
use crate::clt::{CltLaminate, Loads};
use crate::failure::{default_criterion_registry, F12_STAR, MAX_STRESS_ID, TSAI_WU_ID};
use crate::model::{Laminate, Layer, Material, R13, R23, R33T};
use crate::spring_in::SpringInInput;
use std::collections::HashMap;

type Materials = HashMap<String, Material>;

fn material(e1: f64, e2: f64, nu: f64, g: f64, g13: f64, g23: f64) -> Materials {
    let mut m = Material::new("m", "M", e1, e2, nu, g, 1.6e-9);
    (m.g13, m.g23) = (g13, g23);
    HashMap::from([("m".to_string(), m)])
}

fn t300() -> Materials {
    material(181_000.0, 10_300.0, 0.28, 7_170.0, 7_170.0, 3_433.0)
}

fn with(mut materials: Materials, values: &[(&str, f64)]) -> Materials {
    let m = materials.get_mut("m").unwrap();
    m.additional_values.extend(values.iter().map(|(key, value)| (key.to_string(), *value)));
    materials
}

fn plies(thickness: f64, angles: &[f64]) -> Laminate {
    let mut l = Laminate::new("l", "L");
    let ply = |(i, angle): (usize, &f64)| {
        let mut layer = Layer::new(i.to_string(), "p", "m", *angle, thickness);
        layer.criterion_id = Some(MAX_STRESS_ID.to_string());
        layer
    };
    l.layers = angles.iter().enumerate().map(ply).collect();
    l
}

#[track_caller]
fn near(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value} statt {expected}");
}

fn shear(materials: &Materials, thickness: f64, angles: &[f64], q_x: f64, q_y: f64) -> InterlaminarResult {
    let laminate = CltLaminate::new(&plies(thickness, angles), materials).unwrap();
    interlaminar::calculate(&laminate, materials, &TransverseForces { q_x, q_y }).unwrap()
}

#[test]
fn a_single_ply_has_the_parabola_of_a_beam() {
    let result = shear(&material(1000.0, 1000.0, 0.0, 500.0, 5000.0, 3000.0), 1.0, &[0.0], 2.0, 0.0);
    near(result.plies[0].tau_xz.middle, 3.0, 1e-12);
    near(result.plies[0].tau_xz.top, 0.0, 1e-12);
    let (h, k) = (result.stiffness.unwrap(), result.correction.unwrap());
    near(h[0][0], 5000.0 * 5.0 / 6.0, 1e-8);
    near(h[1][1], 3000.0 * 5.0 / 6.0, 1e-8);
    near(k[0], 5.0 / 6.0, 1e-12);
    near(k[1], 5.0 / 6.0, 1e-12);
}

/// Whitney's correction factors and stresses of cross-ply laminates.
#[test]
fn cross_ply_shear() {
    let m = material(25.0, 1.0, 0.0, 0.5, 0.5, 0.2);
    let three = shear(&m, 1.0, &[0.0, 90.0, 0.0], 1.0, 0.0);
    near(three.plies[0].tau_xz.bottom, 25.0 / 54.25, 1e-12);
    near(three.plies[1].tau_xz.top, 25.0 / 54.25, 1e-12);
    near(three.plies[1].tau_xz.middle, 25.125 / 54.25, 1e-12);
    let k = three.correction.unwrap();
    near(k[0], 0.582779, 1e-6);
    near(k[1], 0.802777, 1e-6);
    let thin = shear(&m, 1.0 / 3.0, &[0.0, 90.0, 0.0], 1.0, 0.0);
    near(thin.plies[1].tau_xz.extreme, 1.38940, 1e-5);
    let two = shear(&m, 0.5, &[0.0, 90.0], 1.0, 0.0);
    near(two.plies.iter().fold(0.0, |m: f64, p| m.max(p.tau_xz.extreme.abs())), 2.31715, 1e-5);
    assert!(two.notes.contains(&DetailNote::MembraneForces) && !three.notes.contains(&DetailNote::MembraneForces));
}

const QUASI: [f64; 8] = [0.0, 45.0, -45.0, 90.0, 90.0, -45.0, 45.0, 0.0];

#[test]
fn quasi_isotropic_shear() {
    let x = shear(&t300(), 0.125, &QUASI, 1.0, 0.0);
    near(x.plies.iter().fold(0.0, |m: f64, p| m.max(p.tau_xz.extreme.abs())), 1.22448, 1e-5);
    near(shear(&t300(), 0.125, &QUASI, 0.0, 1.0).plies[3].tau_yz.bottom, 2.20681, 1e-5);
    let h = x.stiffness.unwrap();
    for (row, expected) in h.iter().flatten().zip([3892.37, -167.10, -167.10, 3909.24]) {
        near(*row, expected, 0.01);
    }
    near(x.correction.unwrap()[0], 0.734202, 1e-6);
}

/// The reserve factor is that of the worst place, not only of the three that
/// are shown.
#[test]
fn the_shear_reserve_factor_is_that_of_a_scan() {
    let materials = with(t300(), &[(R13, 90.0), (R23, 40.0)]);
    let result = shear(&materials, 0.2, &[30.0, -50.0, 80.0, 10.0], 12.0, -7.0);
    for ply in &result.plies {
        let [a, b] = [&ply.tau_13, &ply.tau_23].map(|s| s.coefficients);
        let effort = |s: f64| {
            let at = |c: &[f64; 3]| interlaminar::evaluate(c, s);
            (at(&a) / 90.0).hypot(at(&b) / 40.0)
        };
        let scan = (0..=20_000).map(|i| effort(i as f64 / 10_000.0 - 1.0)).fold(0.0, f64::max);
        near(ply.reserve_factor.unwrap() * scan, 1.0, 1e-6);
    }
    let without = shear(&material(181_000.0, 10_300.0, 0.28, 7_170.0, 7_170.0, 0.0), 0.125, &QUASI, 1.0, 0.0);
    assert!(without.stiffness.is_none() && without.correction.is_none());
    assert!(without.plies.iter().all(|p| p.reserve_factor.is_none() && p.strength_missing));
    assert_eq!(without.notes.len(), 3);
}

fn case(n_x: f64, delta_t: f64, keep: bool) -> LoadCase {
    LoadCase {
        name: String::new(),
        loads: Loads { n_x, delta_t, ..Default::default() },
        strains: Default::default(),
        use_strain: [false; 6],
        keep_hygrothermal_constant: keep,
        transverse: TransverseForces::default(),
    }
}

fn strong() -> Materials {
    let mut materials = t300();
    let m = materials.get_mut("m").unwrap();
    (m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) = (1500.0, 1500.0, 40.0, 246.0, 68.0);
    m.additional_values.insert(F12_STAR.to_string(), -0.5);
    (m.alpha_t_par, m.alpha_t_nor) = (2.0e-8, 2.25e-5);
    materials
}

fn strength_of(laminate: &Laminate, materials: &Materials, case: &LoadCase) -> StrengthResult {
    let clt = CltLaminate::new(laminate, materials).unwrap();
    strength::calculate(&clt, materials, &default_criterion_registry(), case).unwrap()
}

fn factor(result: &StrengthResult) -> f64 {
    result.critical.reserve_factor.minimal_reserve_factor
}

#[test]
fn a_load_level_divides_the_reserve_factor() {
    let materials = strong();
    let mut laminate = plies(0.125, &QUASI);
    let plain = strength_of(&laminate, &materials, &case(100.0, 0.0, false));
    // 1.2 at two thirds of the load is 1.8 at all of it.
    for level in [2.0 / 3.0, 0.6, 1.5, 10.0] {
        laminate.layers.iter_mut().for_each(|l| l.criterion_level = level);
        let result = strength_of(&laminate, &materials, &case(100.0, 0.0, false));
        near(factor(&result) * level / factor(&plain), 1.0, 1e-12);
        assert_eq!(result.critical.level, level);
    }
    // The same criterion twice changes nothing, and the first one governs.
    laminate.layers.iter_mut().for_each(|l| {
        l.criterion_level = 1.0;
        l.extra_criteria = vec![MAX_STRESS_ID.to_string()];
    });
    let twice = strength_of(&laminate, &materials, &case(100.0, 0.0, false));
    assert_eq!(serde_json::to_value(&twice.layers).unwrap()[0]["rr_upper"], serde_json::to_value(&plain.layers).unwrap()[0]["rr_upper"]);
    assert_eq!(factor(&twice), factor(&plain));
}

/// With the residual stresses kept constant the level belongs to the
/// mechanical load only: at `RF · level` times the load the criterion is met.
#[test]
fn the_level_leaves_residual_stresses_alone() {
    let materials = strong();
    let mut laminate = plies(0.125, &QUASI);
    laminate.layers.iter_mut().for_each(|l| {
        l.criterion_id = Some(TSAI_WU_ID.to_string());
        l.criterion_level = 0.6;
    });
    let constant = factor(&strength_of(&laminate, &materials, &case(100.0, -80.0, true)));
    laminate.layers.iter_mut().for_each(|l| l.criterion_level = 1.0);
    let (mut low, mut high) = (0.0, 50.0);
    for _ in 0..60 {
        let middle = 0.5 * (low + high);
        // Reserve factor of everything together: 1 where it fails.
        if factor(&strength_of(&laminate, &materials, &case(100.0 * middle, -80.0, false))) > 1.0 { low = middle } else { high = middle }
    }
    near(constant * 0.6 / low, 1.0, 1e-9);
    let broken = strength_of(&laminate, &materials, &case(100.0, -2000.0, true));
    assert_eq!(factor(&broken), 0.0);
    assert_eq!(broken.notes, [DetailNote::ResidualStresses]);
}

#[test]
fn what_cannot_be_judged_is_critical() {
    let mut materials = strong();
    materials.get_mut("m").unwrap().r_nor_ten = 0.0;
    let mut laminate = plies(0.125, &QUASI);
    laminate.layers[2].extra_criteria = vec![TSAI_WU_ID.to_string()];
    let result = strength_of(&laminate, &materials, &case(100.0, 0.0, false));
    assert!(factor(&result).is_nan());
    for level in [0.0, -1.0, 10.1, f64::NAN] {
        laminate.layers[2].extra_levels = vec![level];
        assert!(CltLaminate::new(&laminate, &materials).is_err(), "{level}");
    }
    laminate.layers[2].extra_levels = vec![10.0];
    assert!(CltLaminate::new(&laminate, &materials).is_ok());
}

#[test]
fn the_overview_names_the_worst_load_case_and_what_is_missing() {
    let materials = with(strong(), &[(R13, 90.0), (R23, 40.0)]);
    let registry = default_criterion_registry();
    let laminate = CltLaminate::new(&plies(0.125, &QUASI), &materials).unwrap();
    let shear = LoadCase { transverse: TransverseForces { q_x: 60.0, q_y: 0.0 }, ..case(1.0, 0.0, false) };
    let cases = [case(100.0, 0.0, false), shear.clone(), case(0.0, 0.0, false)];
    let result = strength::overview(&laminate, &materials, &registry, &cases);
    assert_eq!(result.critical, Some(1));
    assert!(!result.incomplete && result.cases[2].unloaded);
    let q = &result.cases[1];
    assert_eq!(q.reserve_factor, Some(q.shear.as_ref().unwrap().reserve_factor));
    // Without strengths nothing is known about the case with shear.
    let result = strength::overview(&laminate, &strong(), &registry, &cases);
    assert_eq!(result.critical, Some(0));
    assert!(result.incomplete && result.cases[1].reserve_factor.is_none() && result.cases[1].has_shear);
    // Loads that cannot be calculated are named with their case.
    let result = strength::overview(&laminate, &materials, &registry, &[case(f64::NAN, 0.0, false)]);
    assert_eq!((result.cases[0].error.clone(), result.incomplete), (Some(DetailError::Loads), true));
}

fn bend(materials: &Materials, thickness: f64, angles: &[f64], inner: f64, moment: f64, zero_around: bool) -> Result<CornerResult, DetailError> {
    let laminate = CltLaminate::new(&plies(thickness, angles), materials).unwrap();
    let radius = inner + 0.5 * laminate.tges();
    let input = SpringInInput { radius, opening_moment: moment, zero_deg_as_circum_dir: zero_around, ..Default::default() };
    corner::calculate(&laminate, materials, &input)
}

/// Lekhnitskii's curved orthotropic beam and Timoshenko's isotropic one.
#[test]
fn homogeneous_corners() {
    let steep = |e1, e2| material(e1, e2, 0.0, 5000.0, 5000.0, 3000.0);
    let thick = bend(&steep(140_000.0, 10_000.0), 4.0, &[0.0], 6.4, 1000.0, true).unwrap();
    near(thick.maximum, 45.5067, 2e-3);
    near(thick.radius.unwrap(), 8.008, 2e-2);
    let thin = bend(&steep(54_300.0, 10_300.0), 3.0, &[0.0], 5.0, 100.0, true).unwrap();
    near(thin.maximum, 7.90267, 4e-4);
    near(thin.radius.unwrap(), 6.212, 2e-2);
    let (a, b, m) = (1.0f64, 2.0f64, 10.0);
    let isotropic = bend(&steep(1000.0, 1000.0), 1.0, &[0.0], a, m, true).unwrap();
    let n = (b * b - a * a).powi(2) - 4.0 * a * a * b * b * (b / a).ln().powi(2);
    let stress = |r: f64| 4.0 * m / n * -(a * a * b * b / (r * r) * (b / a).ln() + b * b * (r / b).ln() + a * a * (a / r).ln());
    let exact = (0..=10_000).map(|i| stress(a + i as f64 * 1e-4).abs()).fold(0.0, f64::max);
    near(isotropic.maximum / exact, 1.0, 1e-4);
}

/// Blocks of plies: ply by ply up to 65 % more than smeared, see correction 9
/// of the specification.
#[test]
fn layered_corners() {
    let m = material(181_000.0, 10_300.0, 0.0, 5_000.0, 5_000.0, 3_433.0);
    let blocks = |list: &[(f64, usize)]| -> Vec<f64> { list.iter().flat_map(|(angle, n)| vec![*angle; *n]).collect() };
    for (stacking, expected, smeared) in [
        (blocks(&[(90.0, 4), (0.0, 8), (90.0, 4)]), 20.8943, 12.6913),
        (blocks(&[(90.0, 8), (0.0, 8)]), 20.1040, 12.6870),
        (blocks(&[(0.0, 8), (90.0, 8)]), 16.0988, 12.6870),
    ] {
        near(bend(&m, 0.125, &stacking, 5.0, 100.0, true).unwrap().maximum, expected, 2e-4 * expected);
        // The same with the plies turned and the corner around the other axis.
        let turned: Vec<f64> = stacking.iter().map(|angle| 90.0 - angle).collect();
        near(bend(&m, 0.125, &turned, 5.0, 100.0, false).unwrap().maximum, expected, 2e-4 * expected);
        let laminate = CltLaminate::new(&plies(0.125, &stacking), &m).unwrap();
        let input = SpringInInput { radius: 6.0, opening_moment: 100.0, ..Default::default() };
        near(corner::Smeared::new(&laminate, &m, &input).peak(), smeared, 1e-2);
    }
}

/// Far from the centre the stress over the thickness is that of the shear of
/// the same plate: 1.22448 M/r here.
#[test]
fn a_large_corner_is_a_plate() {
    let result = bend(&t300(), 0.125, &QUASI, 1.0e4, 100.0, true).unwrap();
    near(result.maximum * result.radius.unwrap() / 100.0, 1.22448, 1e-3);
}

#[test]
fn corners_without_tension_and_without_a_radius() {
    let materials = with(t300(), &[(R33T, 40.0)]);
    let open = bend(&materials, 0.125, &QUASI, 5.0, 100.0, true).unwrap();
    near(open.reserve_factor.unwrap() * open.maximum, 40.0, 1e-9);
    let closing = bend(&materials, 0.125, &QUASI, 5.0, -100.0, true).unwrap();
    assert_eq!((closing.maximum, closing.reserve_factor), (0.0, None));
    assert!(closing.notes.contains(&DetailNote::CornerClosing));
    let unloaded = bend(&materials, 0.125, &QUASI, 5.0, 0.0, true).unwrap();
    assert!(unloaded.maximum == 0.0 && unloaded.notes.contains(&DetailNote::CornerUnloaded));
    assert_eq!(bend(&materials, 0.125, &QUASI, 0.0, 100.0, true), Err(DetailError::InnerRadius { smallest: 0.5 }));
    let error = bend(&material(181_000.0, 0.0, 0.0, 7_170.0, 7_170.0, 0.0), 0.125, &QUASI, 5.0, 100.0, true);
    assert!(error.is_err());
}
