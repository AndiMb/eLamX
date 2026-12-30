//! What must hold for every laminate, whatever the input: equilibrium,
//! independence of coordinates and units, and an answer or a reason for
//! input that makes no sense.

#[path = "common/random.rs"]
mod random;

use elamx_core::carpet::{carpet_plot, CarpetValue};
use elamx_core::clt::*;
use elamx_core::failure::*;
use elamx_core::model::{Laminate, Layer, Material};
use random::Random;
use std::collections::HashMap;
use std::time::Instant;

type Materials = HashMap<String, Material>;
const LOADED: [bool; 6] = [false; 6];

struct Case {
    laminate: Laminate,
    materials: Materials,
    loads: Loads,
}

/// One to eight plies of two materials with registered criteria.
fn case(random: &mut Random) -> Case {
    let mut ids: Vec<String> = default_criterion_registry().into_keys().filter(|id| id != VON_MISES_ID && id != TRESCA_ID).collect();
    ids.sort();
    let materials = HashMap::from([("a".to_string(), random.material("a")), ("b".to_string(), random.material("b"))]);
    let mut laminate = Laminate::new("l", "l");
    laminate.symmetric = random.chance(2);
    laminate.with_middle_layer = random.chance(3);
    laminate.invert_z = random.chance(3);
    laminate.offset = if random.chance(3) { random.within(-0.5, 0.5) } else { 0.0 };
    for i in 0..1 + random.index(8) {
        let angle = if random.chance(2) { [0.0, 45.0, -45.0, 90.0][random.index(4)] } else { random.within(-90.0, 90.0) };
        let mut layer = Layer::new(format!("{i}"), "", if random.chance(3) { "b" } else { "a" }, angle, random.within(0.1, 0.4));
        layer.criterion_id = Some(ids[random.index(ids.len())].clone());
        laminate.layers.push(layer);
    }
    let loads = Loads {
        n_x: random.within(-300.0, 300.0),
        n_y: random.within(-100.0, 100.0),
        n_xy: random.within(-50.0, 50.0),
        m_x: random.within(-20.0, 20.0),
        m_y: random.within(-10.0, 10.0),
        m_xy: random.within(-10.0, 10.0),
        delta_t: if random.chance(2) { random.within(-150.0, 50.0) } else { 0.0 },
        delta_h: if random.chance(3) { random.within(0.0, 1.0) } else { 0.0 },
        ..Default::default()
    };
    Case { laminate, materials, loads }
}

fn solve(case: &Case) -> (CltLaminate, Loads, Strains, Vec<LayerResult>) {
    let clt = CltLaminate::new(&case.laminate, &case.materials).unwrap();
    let (mut loads, mut strains) = (case.loads, Strains::default());
    determine_values(&clt, &mut loads, &mut strains, &LOADED);
    let results = get_layer_results(&clt, &loads, &strains, &case.materials, &default_criterion_registry()).unwrap();
    (clt, loads, strains, results)
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= tolerance * a.abs().max(b.abs())
}

fn factors(results: &[LayerResult]) -> Vec<f64> {
    results.iter().flat_map(|r| [r.rr_lower.minimal_reserve_factor, r.rr_upper.minimal_reserve_factor]).collect()
}

/// Reserve factors as equal as the loads' rounding allows.
fn assert_same_factors(seed: u64, a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert!(close(*a, *b, 1e-6), "seed {seed}: {a} {b}");
    }
}

#[test]
fn the_ply_stresses_carry_the_load() {
    for seed in 0..500 {
        let case = case(&mut Random::new(seed));
        let (clt, loads, _, results) = solve(&case);
        let mut resultant = [0.0; 6];
        let mut size = [1e-9; 6];
        for (ply, layer) in results.iter().zip(clt.layers()) {
            for i in 0..3 {
                // Linear over the thickness, so Simpson's rule is exact.
                let (low, high) = (ply.sss_lower_global.stress[i], ply.sss_upper_global.stress[i]);
                let middle = 0.5 * (low + high);
                let (z0, z1) = (layer.zm - layer.thickness / 2.0, layer.zm + layer.thickness / 2.0);
                let force = layer.thickness * middle;
                let moment = layer.thickness / 6.0 * (low * z0 + 4.0 * middle * layer.zm + high * z1);
                resultant[i] += force;
                resultant[i + 3] += moment;
                size[i] += force.abs();
                size[i + 3] += moment.abs();
            }
        }
        for (i, expected) in loads.force_moment_vector().iter().enumerate() {
            let error = (resultant[i] - expected).abs();
            assert!(error <= 1e-9 * (size[i] + expected.abs() + size[0]), "seed {seed} [{i}]: {} carried of {expected}", resultant[i]);
        }
    }
}

#[test]
fn turning_laminate_and_load_together_changes_nothing() {
    for seed in 0..300 {
        let mut random = Random::new(seed);
        let one = case(&mut random);
        let turn = random.within(-180.0, 180.0);
        let (s, c) = turn.to_radians().sin_cos();
        // Tensor components in axes turned by -turn: the load follows the plies.
        let rotate = |x: f64, y: f64, xy: f64| {
            (c * c * x + s * s * y - 2.0 * s * c * xy, s * s * x + c * c * y + 2.0 * s * c * xy, s * c * (x - y) + (c * c - s * s) * xy)
        };
        let mut laminate = one.laminate.clone();
        for layer in &mut laminate.layers {
            let angle = layer.angle() + turn;
            layer.set_angle(angle);
        }
        let mut loads = one.loads;
        (loads.n_x, loads.n_y, loads.n_xy) = rotate(loads.n_x, loads.n_y, loads.n_xy);
        (loads.m_x, loads.m_y, loads.m_xy) = rotate(loads.m_x, loads.m_y, loads.m_xy);
        let other = Case { laminate, materials: one.materials.clone(), loads };
        let (a, b) = (solve(&one).3, solve(&other).3);
        for (a, b) in a.iter().zip(&b) {
            let size = a.sss_lower.stress.iter().fold(1e-6_f64, |m, v| m.max(v.abs()));
            for i in 0..3 {
                assert!((a.sss_lower.stress[i] - b.sss_lower.stress[i]).abs() < 1e-8 * size, "seed {seed}: {:?} {:?}", a.sss_lower, b.sss_lower);
            }
        }
        assert_same_factors(seed, &factors(&a), &factors(&b));
    }
}

#[test]
fn a_load_k_times_as_large_has_k_times_the_stress() {
    for seed in 0..300 {
        let mut random = Random::new(seed);
        let one = case(&mut random);
        let k = 10f64.powf(random.within(-3.0, 3.0));
        let mut loads = one.loads;
        for v in [&mut loads.n_x, &mut loads.n_y, &mut loads.n_xy, &mut loads.m_x, &mut loads.m_y, &mut loads.m_xy, &mut loads.delta_t, &mut loads.delta_h] {
            *v *= k;
        }
        let other = Case { laminate: one.laminate.clone(), materials: one.materials.clone(), loads };
        let (a, b) = (solve(&one).3, solve(&other).3);
        let scaled: Vec<f64> = factors(&b).iter().map(|rf| rf * k).collect();
        assert_same_factors(seed, &factors(&a), &scaled);
    }
}

/// Upside down: the plies in reverse order, the offset, the bending moments
/// negated. Every ply is where it was, seen from the other side.
#[test]
fn a_laminate_turned_over_has_the_same_factors() {
    for seed in 0..300 {
        let one = case(&mut Random::new(seed));
        let mut laminate = Laminate::new("l", "l");
        laminate.offset = -one.laminate.offset;
        for (i, ply) in one.laminate.all_layers().iter().rev().enumerate() {
            let mut layer = Layer::new(format!("{i}"), "", ply.material_id, ply.angle, ply.thickness);
            layer.criterion_id = ply.criterion_id.map(str::to_string);
            laminate.layers.push(layer);
        }
        let mut loads = one.loads;
        (loads.m_x, loads.m_y, loads.m_xy) = (-loads.m_x, -loads.m_y, -loads.m_xy);
        let other = Case { laminate, materials: one.materials.clone(), loads };
        let mut turned = factors(&solve(&other).3);
        turned.reverse();
        assert_same_factors(seed, &factors(&solve(&one).3), &turned);
    }
}

#[test]
fn prescribing_the_resulting_strains_gives_the_loads_back() {
    for seed in 0..300 {
        let mut random = Random::new(seed);
        let case = case(&mut random);
        let (clt, loads, strains, _) = solve(&case);
        let use_strain: [bool; 6] = std::array::from_fn(|_| random.chance(2));
        let mut mixed = loads;
        for (i, v) in [&mut mixed.n_x, &mut mixed.n_y, &mut mixed.n_xy, &mut mixed.m_x, &mut mixed.m_y, &mut mixed.m_xy].into_iter().enumerate() {
            if use_strain[i] {
                *v = f64::NAN; // not an input here
            }
        }
        let mut again = strains;
        determine_values(&clt, &mut mixed, &mut again, &use_strain);
        let size = loads.force_moment_vector().iter().fold(1.0_f64, |m, v| m.max(v.abs()));
        for (a, b) in loads.force_moment_vector().iter().zip(mixed.force_moment_vector()) {
            assert!((a - b).abs() < 1e-7 * size, "seed {seed} {use_strain:?}: {a} {b}");
        }
    }
}

#[test]
fn the_factor_beside_constant_temperature_is_a_load_factor() {
    let registry = default_criterion_registry();
    for seed in 0..300 {
        let mut case = case(&mut Random::new(seed));
        let kept = |case: &Case| {
            let (clt, loads, strains, plain) = solve(case);
            let kept = get_layer_results_keeping_hygrothermal(&clt, &loads, &strains, &LOADED, &case.materials, &registry).unwrap();
            (factors(&plain), factors(&kept))
        };
        let (_, factors_kept) = kept(&case);
        // The mechanical load times the smallest factor, the temperature as it
        // is: exactly one ply is on its surface.
        let smallest = factors_kept.iter().copied().fold(f64::INFINITY, f64::min);
        if smallest > 0.0 && smallest.is_finite() {
            let mut at = Case { laminate: case.laminate.clone(), materials: case.materials.clone(), loads: case.loads };
            for v in [&mut at.loads.n_x, &mut at.loads.n_y, &mut at.loads.n_xy, &mut at.loads.m_x, &mut at.loads.m_y, &mut at.loads.m_xy] {
                *v *= smallest * (1.0 - 1e-7);
            }
            let there = factors(&solve(&at).3).into_iter().fold(f64::INFINITY, f64::min);
            assert!(there > 1.0 - 1e-6, "seed {seed}: {smallest} gives {there}");
        }
        // Without temperature and moisture both questions are the same.
        case.loads.delta_t = 0.0;
        case.loads.delta_h = 0.0;
        let (plain, kept) = kept(&case);
        assert_same_factors(seed, &plain, &kept);
    }
}

#[test]
fn last_ply_failure_starts_with_the_analysis_and_ends() {
    let registry = default_criterion_registry();
    for seed in 0..200 {
        let mut random = Random::new(seed);
        let case = case(&mut random);
        let input = LastPlyFailureInput {
            loads: case.loads,
            degradation_factor: [0.0, 0.1, 1.0][random.index(3)],
            degrade_all_on_fibre_failure: random.chance(2),
            keep_hygrothermal_constant: random.chance(2),
            j_a: 1.0,
            ..Default::default()
        };
        let result = calculate_last_ply_failure(&case.laminate, &case.materials, &registry, &input).unwrap();
        let plies = case.laminate.all_layers().len();
        assert!((1..=2 * plies).contains(&result.iterations.len()), "seed {seed}: {} steps", result.iterations.len());
        if !input.keep_hygrothermal_constant {
            assert_same_factors(seed, &factors(&solve(&case).3), &factors(&result.iterations[0].layer_results));
        }
        for step in &result.iterations {
            let smallest = factors(&step.layer_results).into_iter().fold(f64::INFINITY, f64::min);
            assert!(step.reserve_factor.is_nan() || step.reserve_factor >= smallest - 1e-9 * smallest.abs(), "seed {seed}");
        }
    }
}

/// Zeros, infinities, NaN, negative thickness, overflow: an answer or an
/// error, never a panic, never a NaN factor without a reason, never a safe ply
/// out of NaN strains.
#[test]
fn extreme_input_gives_a_factor_or_a_reason() {
    let start = Instant::now();
    let registry = default_criterion_registry();
    let mut refused = 0;
    for seed in 0..4000 {
        let mut random = Random::new(seed);
        let mut case = case(&mut random);
        for _ in 0..=random.index(2) {
            let value = random.extreme();
            let m = case.materials.get_mut("a").unwrap();
            match random.index(6) {
                0 => {
                    let i = random.index(case.laminate.layers.len());
                    case.laminate.layers[i].thickness = value;
                }
                1 => {
                    let i = random.index(case.laminate.layers.len());
                    case.laminate.layers[i].set_angle(value);
                }
                2 => case.laminate.offset = value,
                3 => {
                    let fields = [&mut m.e_par, &mut m.e_nor, &mut m.nue12, &mut m.g, &mut m.alpha_t_nor, &mut m.r_nor_ten];
                    let i = random.index(fields.len());
                    *fields.into_iter().nth(i).unwrap() = value;
                }
                4 => case.laminate.layers.clear(),
                _ => {
                    let l = &mut case.loads;
                    let fields = [&mut l.n_x, &mut l.m_y, &mut l.delta_t, &mut l.delta_h];
                    let i = random.index(fields.len());
                    *fields.into_iter().nth(i).unwrap() = value;
                }
            }
            if case.laminate.layers.is_empty() {
                break;
            }
        }
        if let Err(error) = CltLaminate::new(&case.laminate, &case.materials) {
            assert!(!error.to_string().is_empty());
            refused += 1;
            continue;
        }
        let (clt, loads, strains, results) = solve(&case);
        let kept = get_layer_results_keeping_hygrothermal(&clt, &loads, &strains, &LOADED, &case.materials, &registry).unwrap();
        for ply in results.iter().chain(&kept) {
            for (rf, state) in [(&ply.rr_lower, &ply.sss_lower), (&ply.rr_upper, &ply.sss_upper)] {
                let value = rf.minimal_reserve_factor;
                assert!(value >= 0.0 || (value.is_nan() && rf.note.is_some()), "seed {seed}: {rf:?}");
                assert!(value.is_nan() || state.stress.iter().all(|v| v.is_finite()), "seed {seed}: {rf:?} from {state:?}");
            }
        }
        let input = LastPlyFailureInput { loads: case.loads, keep_hygrothermal_constant: random.chance(2), ..Default::default() };
        if let Ok(lpf) = calculate_last_ply_failure(&case.laminate, &case.materials, &registry, &input) {
            assert!(lpf.iterations.len() <= 2 * clt.layers().len());
            for event in [lpf.first_fibre_failure, lpf.first_matrix_failure, lpf.first_epsilon, lpf.exceedance_factor].into_iter().flatten() {
                assert!(event.reserve_factor >= 0.0, "seed {seed}: {event:?}");
            }
        }
        let vessel = PressureVesselInput { pressure: if random.chance(3) { random.extreme() } else { 1.0 }, radius: if random.chance(3) { random.extreme() } else { 100.0 }, radius_type: RadiusType::Mean, ..Default::default() };
        let _ = calculate_pressure_vessel(&clt, &case.materials, &registry, &vessel);
        let body = LaminateEnvelopeInput { kind: LaminateFailureKind::Final, alpha_steps: 4, beta_steps: 4 };
        if let Ok(body) = laminate_envelope(&case.laminate, &case.materials, &registry, &body) {
            assert!(body.points.iter().flatten().filter_map(|p| p.load).flatten().all(f64::is_finite), "seed {seed}");
        }
    }
    assert!((500..3000).contains(&refused), "{refused} of 4000 refused");
    assert!(start.elapsed().as_secs() < 60, "took {:?}", start.elapsed());
}

/// The ends of the carpet plot are the laminates they stand for.
#[test]
fn carpet_plots_end_at_real_laminates() {
    let mut random = Random::new(3);
    for _ in 0..50 {
        let m = random.material("a");
        let plot = carpet_plot(&m, CarpetValue::Ex);
        for curve in &plot.curves {
            assert!(curve.values.iter().all(|v| v.is_finite() && *v > 0.0));
        }
        // All 0 degree plies: the ply's own modulus.
        let all_0 = plot.curves.last().unwrap().values[0];
        assert!(close(all_0, m.e_par, 1e-9), "{all_0} {}", m.e_par);
    }
}
