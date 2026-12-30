//! Input the methods are not made for: a message, never a number. The cases
//! are those of eLamX's own tests (`CriterionValidityTest`,
//! `LaminateCalculationTest`, `LastPlyFailureTest`, branch `robust-3.3`).

#[path = "common/random.rs"]
mod random;

use elamx_core::clt::*;
use elamx_core::failure::*;
use elamx_core::model::{Laminate, Layer, Material, StressStrainState};
use random::Random;
use std::collections::HashMap;

const LOADED: [bool; 6] = [false; 6];

/// The CFRP of eLamX's tests.
fn cfrp() -> Material {
    let mut m = Material::new("m", "CFRP", 141000.0, 9340.0, 0.35, 4500.0, 1.7e-9);
    (m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) = (2000.0, 1250.0, 60.0, 200.0, 90.0);
    m.additional_values = default_additional_values();
    m
}

fn with_strengths(xt: f64, xc: f64, yt: f64, yc: f64, s: f64) -> Material {
    Material { r_par_ten: xt, r_par_com: xc, r_nor_ten: yt, r_nor_com: yc, r_shear: s, ..cfrp() }
}

fn state(m: &Material, stress: [f64; 3]) -> StressStrainState {
    let strain = [
        stress[0] / m.e_par - m.nue12 * stress[1] / m.e_par,
        stress[1] / m.e_nor - m.nue12 * stress[0] / m.e_par,
        stress[2] / m.g,
    ];
    StressStrainState { stress, strain }
}

fn rf(id: &str, m: &Material, stress: [f64; 3]) -> ReserveFactor {
    default_criterion_registry()[id].reserve_factor(m, None, &state(m, stress)).unwrap()
}

fn assert_refused(id: &str, m: &Material, stress: [f64; 3]) {
    let result = rf(id, m, stress);
    assert!(result.minimal_reserve_factor.is_nan(), "{id}: RF = {}", result.minimal_reserve_factor);
    // Named, not merely undefined.
    let note = result.note.unwrap_or_else(|| panic!("{id}: no reason"));
    assert!(note != ReserveFactorNote::Undefined, "{id}: {note}");
}

fn stack(angles: &[f64], thickness: f64, criterion: &str) -> Laminate {
    let mut laminate = Laminate::new("l", "l");
    for (i, angle) in angles.iter().enumerate() {
        let mut layer = Layer::new(format!("{i}"), "ply", "m", *angle, thickness);
        layer.criterion_id = Some(criterion.to_string());
        laminate.layers.push(layer);
    }
    laminate
}

fn catalogue(m: Material) -> HashMap<String, Material> {
    HashMap::from([("m".to_string(), m)])
}

/// Finding 1: swapped moduli gave finite, meaningless strains.
#[test]
fn inadmissible_laminates_are_refused() {
    let refused = |name: &str, change: fn(&mut Material), thickness: f64, offset: f64| {
        let mut m = cfrp();
        m.name = name.to_string();
        change(&mut m);
        let mut laminate = stack(&[0.0, 0.0], thickness, MAX_STRESS_ID);
        laminate.offset = offset;
        CltLaminate::new(&laminate, &catalogue(m)).map(|_| ()).expect_err(name).to_string()
    };
    let swapped = refused("swapped", |m| (m.e_par, m.e_nor) = (9000.0, 141000.0), 0.125, 0.0);
    assert!(swapped.contains("swapped"), "{swapped}");
    assert!(refused("negative", |m| m.e_nor = -9000.0, 0.125, 0.0).contains("negative"));
    assert!(refused("shear", |m| m.g = -4500.0, 0.125, 0.0).contains("shear"));
    assert!(refused("zero", |m| m.e_par = 0.0, 0.125, 0.0).contains("zero"));
    refused("infinite", |m| m.e_par = f64::INFINITY, 0.125, 0.0);
    refused("Poisson", |m| m.nue12 = 4.0, 0.125, 0.0);
    refused("Poisson is NaN", |m| m.nue12 = f64::NAN, 0.125, 0.0);
    refused("expansion", |m| m.alpha_t_nor = f64::NAN, 0.125, 0.0);
    refused("thickness", |_| {}, -0.125, 0.0);
    refused("offset", |_| {}, 0.125, f64::INFINITY);
    // No stiffness across the fibres, and none of the fibres runs there.
    refused("net", |m| (m.e_nor, m.g) = (0.0, 0.0), 0.125, 0.0);
    refused("no thickness", |_| {}, 0.0, 0.0);

    assert!(CltLaminate::new(&stack(&[0.0, 90.0], 0.125, MAX_STRESS_ID), &catalogue(cfrp())).is_ok());
    assert!(CltLaminate::new(&stack(&[], 0.125, MAX_STRESS_ID), &catalogue(cfrp())).is_ok());
}

/// Finding 1: netting analysis stays possible while the fibres carry all loads.
#[test]
fn netting_analysis_is_allowed() {
    let net = Material { e_nor: 0.0, nue12: 0.0, g: 0.0, ..cfrp() };
    let clt = CltLaminate::new(&stack(&[0.0, 90.0, 45.0, -45.0, 0.0, 90.0], 0.125, MAX_STRESS_ID), &catalogue(net)).unwrap();
    let (mut loads, mut strains) = (Loads { n_x: 100.0, ..Default::default() }, Strains::default());
    determine_values(&clt, &mut loads, &mut strains, &LOADED);
    assert!(strains.epsilon_x > 0.0);
}

/// Finding 2: neither the thickness nor the unit decides about symmetry.
#[test]
fn symmetry_does_not_depend_on_the_thickness() {
    let symmetric: Vec<f64> = (0..100).map(|i| 17.0 * f64::from(i.min(99 - i))).collect();
    let mut unsymmetric = vec![0.0; 100];
    unsymmetric[0] = 1.0e-6;
    for thickness in [1.0e-6, 1.0e-3, 0.125, 10.0, 1.0e3] {
        let is_symmetric = |angles: &[f64]| {
            CltLaminate::new(&stack(angles, thickness, MAX_STRESS_ID), &catalogue(cfrp())).unwrap().is_symmetric()
        };
        assert!(is_symmetric(&symmetric), "t = {thickness}");
        assert!(!is_symmetric(&unsymmetric), "t = {thickness}");
    }
}

/// Finding 3: without a kink angle the ply bore any compression.
#[test]
fn a_missing_kink_angle_is_reported() {
    assert_refused(LS_DYNA_DAIMLER_CAMANHO_ID, &with_strengths(1901.4, 411.47, 20.686, 186.10, 131.24), [-411.47, 0.0, 0.0]);
    assert_refused(LS_DYNA_DAIMLER_PINHO_ID, &with_strengths(2600.2, 408.22, 54.599, 94.150, 135.63), [-408.22, 0.0, 0.0]);
}

/// Finding 3: where there is one, the ply fails at its compressive strength -
/// Pinho also tries inclined planes, so there somewhat before it, never after.
#[test]
fn the_compressive_strength_is_reached() {
    let registry = default_criterion_registry();
    for (id, lowest) in [(LS_DYNA_DAIMLER_CAMANHO_ID, 1.0 - 1.0e-9), (LS_DYNA_DAIMLER_PINHO_ID, 0.8)] {
        let mut random = Random::new(1);
        let mut checked = 0;
        for _ in 0..1000 {
            let xc = random.within(300.0, 1800.0);
            let m = with_strengths(2000.0, xc, 60.0, random.within(80.0, 280.0), random.within(20.0, 170.0));
            let criterion = &registry[id];
            if criterion.input_error(&m, &criterion.resolve(&m).unwrap()).is_none() {
                let factor = rf(id, &m, [-xc, 0.0, 0.0]).minimal_reserve_factor;
                assert!(factor <= 1.0 + 1.0e-9 && factor > lowest, "{id}: {factor} for {m:?}");
                checked += 1;
            }
        }
        assert!(checked > 700, "{id}: {checked}");
    }
}

/// Finding 4: losing its shear modulus must not make the ply indestructible.
#[test]
fn pinho_with_a_degraded_shear_modulus() {
    let mut previous = 1.0;
    for g in [4500.0, 1300.0, 1250.0, 1000.0, 450.0, 45.0, 4.5e-3] {
        let factor = rf(LS_DYNA_DAIMLER_PINHO_ID, &Material { g, ..cfrp() }, [-1250.0, 0.0, 0.0]).minimal_reserve_factor;
        assert!(factor <= previous * (1.0 + 1.0e-6), "G = {g}: {factor}");
        previous = factor;
    }
}

/// Finding 5: an open failure body gave NaN or negative factors.
#[test]
fn open_failure_bodies_are_reported() {
    let m = with_strengths(17.146, 57.695, 77.257, 137.31, 25.679);
    assert_refused(HOFFMAN_ID, &m, [-2.805, -11.886, 1.907]);
    assert_refused(TSAI_HILL_ID, &m, [10.0, 25.0, 0.0]);
    assert_refused(ABAQUS_AZZI_TSAI_HILL_ID, &m, [10.0, -25.0, 0.0]);
    for (id, key) in [
        (TSAI_WU_ID, "tsai_wu.f12_star"),
        (ZTL_ID, "ztl.f12_star"),
        (ABAQUS_TSAI_WU_ID, "abaqus_tsai_wu.f12_star"),
        (AUTODESK_TSAI_WU_ID, "autodesk_tsai_wu.f12_star"),
    ] {
        let mut m = cfrp();
        m.additional_values.insert(key.to_string(), -1.2);
        assert_refused(id, &m, [1000.0, 100.0, 0.0]);
    }
}

/// Findings 6 and 7.
#[test]
fn invalid_parameters_are_reported() {
    assert_refused(PUCK_ID, &with_strengths(1500.0, 900.0, 291.76, 300.0, 5.0144), [0.0, 291.76, 0.0]);
    for (id, key, value) in [
        (MAX_STRAIN_ID, EPS_X, 0.0),
        (MAX_STRAIN_ID, EPS_Y, 0.0),
        (MAX_STRAIN_ID, GAMMA_XY, -0.001),
        (ROTEM_ID, ROTEM_RMT, 0.0),
        (ROTEM_ID, ROTEM_RMC, 0.0),
        (ROTEM_ID, ROTEM_EM, -1.0),
        (FMC_ID, FMC_M, 0.0),
        (LS_DYNA_DAIMLER_CAMANHO_ID, LS_DYNA_CAMANHO_G1C, -0.1),
        (LS_DYNA_DAIMLER_CAMANHO_ID, LS_DYNA_CAMANHO_G2C, 0.0),
        (LS_DYNA_DAIMLER_PINHO_ID, LS_DYNA_PINHO_ALPHA_0, 0.0),
        (LS_DYNA_DAIMLER_PINHO_ID, LS_DYNA_PINHO_ALPHA_0, 120.0),
        (LS_DYNA_CHANG_CHANG_ID, LS_DYNA_CHANG_CHANG_BETA, -1.0),
        (LS_DYNA_TSAI_WU_ID, LS_DYNA_TSAI_WU_BETA, f64::NAN),
        (AUTODESK_HASHIN_ID, AUTODESK_R23, 0.0),
        (AUTODESK_HASHIN_ID, AUTODESK_ALPHA, -1.0),
    ] {
        let mut m = cfrp();
        assert!(m.additional_values.insert(key.to_string(), value).is_some(), "{key}");
        assert_refused(id, &m, [-100.0, 10.0, 20.0]);
    }
}

/// Finding 7: G1c = 0 is allowed, and left 0/0 of transverse tension.
#[test]
fn camanho_without_a_mode_one_toughness() {
    let mut m = cfrp();
    m.additional_values.insert(LS_DYNA_CAMANHO_G1C.to_string(), 0.0);
    let factor = rf(LS_DYNA_DAIMLER_CAMANHO_ID, &m, [0.0, 30.0, 0.0]).minimal_reserve_factor;
    assert!((factor - 2.0).abs() < 1.0e-12, "{factor}");
}

/// The usual materials are not affected.
#[test]
fn usual_materials_are_accepted() {
    let mut metal = with_strengths(300.0, 300.0, 300.0, 300.0, 173.2);
    (metal.e_par, metal.e_nor, metal.nue12, metal.g) = (70000.0, 70000.0, 0.3, 70000.0 / 2.6);
    for (id, criterion) in default_criterion_registry() {
        let mut materials = vec![cfrp()];
        if !id.contains("daimler") {
            materials.push(metal.clone());
        }
        for m in &materials {
            assert_eq!(criterion.input_error(m, &criterion.resolve(m).unwrap()), None, "{id}");
        }
    }
}

fn lpf(angles: &[f64], loads: Loads, factor: f64, degrade_all: bool, criterion: &str) -> Result<LastPlyFailureResult, String> {
    let input = LastPlyFailureInput {
        loads,
        degradation_factor: factor,
        degrade_all_on_fibre_failure: degrade_all,
        j_a: 1.0,
        ..Default::default()
    };
    calculate_last_ply_failure(&stack(angles, 0.125, criterion), &catalogue(cfrp()), &default_criterion_registry(), &input)
        .map_err(|e| e.to_string())
}

fn order(result: &LastPlyFailureResult) -> Vec<usize> {
    result.iterations.iter().map(|i| i.layer_number).collect()
}

/// Finding 8: a factor of 0 gave 0/0; it has to do what a very small one does.
#[test]
fn a_degradation_factor_of_zero_works_and_impossible_ones_are_refused() {
    let loads = Loads { n_x: 100.0, ..Default::default() };
    for criterion in [PUCK_ID, MAX_STRESS_ID] {
        for degrade_all in [true, false] {
            let run = |factor| lpf(&[0.0, 90.0, 45.0, -45.0, 0.0], loads, factor, degrade_all, criterion).unwrap();
            let (expected, actual) = (run(1.0e-9), run(0.0));
            assert_eq!(order(&expected), order(&actual));
            assert_eq!(expected.exceedance_factor, actual.exceedance_factor);
            assert!(actual.iterations.iter().all(|i| i.reserve_factor >= 0.0), "{:?}", order(&actual));
        }
    }
    for factor in [-0.1, 1.1, f64::NAN] {
        assert!(lpf(&[0.0, 90.0], loads, factor, true, PUCK_ID).is_err(), "{factor}");
    }
}

/// Finding 8: what is left of the laminate cannot carry every load any more -
/// the sequence ends there, with the steps so far.
#[test]
fn the_sequence_ends_when_the_rest_carries_nothing() {
    let mut m = cfrp();
    (m.e_nor, m.g) = (1.0e-5, 1.0e-5);
    let input = LastPlyFailureInput {
        loads: Loads { n_x: 100.0, ..Default::default() },
        degradation_factor: 0.0,
        degrade_all_on_fibre_failure: true,
        ..Default::default()
    };
    let laminate = stack(&[0.0, 45.0, 90.0, -45.0], 0.125, MAX_STRESS_ID);
    let result = calculate_last_ply_failure(&laminate, &catalogue(m), &default_criterion_registry(), &input).unwrap();
    assert!((1..8).contains(&result.iterations.len()));
    assert!(result.iterations.iter().all(|i| i.reserve_factor.is_finite()), "{:?}", order(&result));
}

/// Finding 9: equally loaded plies fail in the order of the stack, not in that
/// of the rounding errors, which depends on the size of the load.
#[test]
fn the_order_of_failure_does_not_depend_on_the_load_level() {
    let angles = [0.0, 0.0, -80.81, 135.0, 135.0, -80.81, 0.0, 0.0];
    let run = |scale: f64| {
        let loads = Loads { n_x: -48.07 * scale, n_y: 28.21 * scale, n_xy: -94.45 * scale, ..Default::default() };
        lpf(&angles, loads, 0.1, true, TSAI_HILL_ID).unwrap()
    };
    let expected = run(1.0);
    for i in 1..50 {
        let scale = 1.37_f64.powi(i - 25);
        let actual = run(scale);
        assert_eq!(order(&expected), order(&actual), "times {scale}");
        for (a, b) in expected.iterations.iter().zip(&actual.iterations) {
            assert!((a.reserve_factor - b.reserve_factor * scale).abs() <= 1.0e-6 * a.reserve_factor, "times {scale}");
        }
    }
}

/// Finding 17: a ply without a factor is named, not left out of the body.
#[test]
fn plies_without_a_factor_are_named_in_the_failure_body() {
    let mut registry = default_criterion_registry();
    registry.insert("larc03".to_string(), Box::new(AnsysLarc03));
    let mut laminate = stack(&[0.0, 45.0, -45.0, 90.0], 0.125, MAX_STRESS_ID);
    // LaRC03 has no factor for a ply without shear stiffness.
    laminate.layers[1].criterion_id = Some("larc03".to_string());
    let input = LaminateEnvelopeInput { kind: LaminateFailureKind::Final, alpha_steps: 8, beta_steps: 8 };
    let error = laminate_envelope(&laminate, &catalogue(cfrp()), &registry, &input).map(|_| ()).unwrap_err().to_string();
    assert!(error.contains("ply 2"), "{error}");
}
