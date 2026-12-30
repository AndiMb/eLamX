//! What must hold for every failure criterion, whatever the input: properties
//! rather than numbers. The numbers are compared with eLamX in `java_dump.rs`.

#[path = "common/random.rs"]
mod random;

use elamx_core::failure::*;
use elamx_core::model::{Laminate, Layer, Material, StressStrainState};
use random::Random;
use std::collections::HashMap;
use std::time::Instant;

fn criteria() -> Vec<(String, Box<dyn Criterion>)> {
    let mut all: Vec<_> = default_criterion_registry().into_iter().collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(all.len(), 26);
    all
}

/// LaRC03 is not registered, in eLamX neither, and its factor is no load
/// factor: the kink angle depends on the size and the sign of the load. All it
/// has to do is answer.
#[test]
fn larc03_does_not_panic() {
    for seed in 0..5000 {
        let mut random = Random::new(seed);
        let mut m = random.material("m");
        let ctx = context(&mut random);
        let mut s = random_state(&mut random, &m);
        s.stress[random.index(3)] = random.extreme();
        m.g = if random.chance(3) { random.extreme() } else { m.g };
        let _ = AnsysLarc03.reserve_factor(&m, Some(&ctx), &s);
    }
}

/// Strains that belong to the stresses.
fn state(material: &Material, stress: [f64; 3]) -> StressStrainState {
    let strain = [
        stress[0] / material.e_par - material.nue12 * stress[1] / material.e_par,
        stress[1] / material.e_nor - material.nue12 * stress[0] / material.e_par,
        stress[2] / material.g,
    ];
    StressStrainState { stress, strain }
}

fn times(s: &StressStrainState, k: f64) -> StressStrainState {
    StressStrainState { stress: s.stress.map(|v| v * k), strain: s.strain.map(|v| v * k) }
}

fn random_state(random: &mut Random, material: &Material) -> StressStrainState {
    let mut stress = [
        random.within(-1.5, 1.5) * material.r_par_com,
        random.within(-1.5, 1.5) * material.r_nor_ten,
        random.within(-1.5, 1.5) * material.r_shear,
    ];
    if random.chance(4) {
        stress[random.index(3)] = 0.0;
    }
    state(material, stress)
}

fn context(random: &mut Random) -> LayerContext {
    let embedded = random.chance(2);
    LayerContext {
        angle_deg: random.within(-90.0, 90.0),
        embedded,
        embedded_thickness: if embedded { random.within(0.1, 1.5) } else { 0.0 },
    }
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= tolerance * a.abs().max(b.abs())
}

/// Runs `check` on many random plies for every criterion.
fn for_all(count: u64, mut check: impl FnMut(&str, &dyn Criterion, &Material, &LayerContext, &StressStrainState, &mut Random)) {
    for (id, criterion) in criteria() {
        for seed in 0..count {
            let mut random = Random::new(seed);
            // `limits.rs` has the materials a criterion refuses.
            let mut material = random.material("m");
            while criterion.input_error(&material, &criterion.resolve(&material).unwrap()).is_some() {
                material = random.material("m");
            }
            let ctx = context(&mut random);
            let s = random_state(&mut random, &material);
            check(&id, criterion.as_ref(), &material, &ctx, &s, &mut random);
        }
    }
}

fn factor(c: &dyn Criterion, m: &Material, ctx: &LayerContext, s: &StressStrainState) -> f64 {
    c.reserve_factor(m, Some(ctx), s).unwrap().minimal_reserve_factor
}

#[test]
fn the_reserve_factor_leads_onto_the_failure_surface() {
    for_all(400, |id, c, m, ctx, s, _| {
        let rf = factor(c, m, ctx, s);
        assert!(rf > 0.0, "{id} {s:?}: {rf}");
        if rf.is_finite() {
            let there = factor(c, m, ctx, &times(s, rf));
            assert!(close(there, 1.0, 1e-9), "{id} {s:?}: RF {rf}, there {there}");
        }
    });
}

#[test]
fn a_load_k_times_as_large_has_a_kth_of_the_reserve_factor() {
    for_all(300, |id, c, m, ctx, s, random| {
        let k = 10f64.powf(random.within(-3.0, 3.0));
        let (one, scaled) = (factor(c, m, ctx, s), factor(c, m, ctx, &times(s, k)));
        assert!(close(one, scaled * k, 1e-9), "{id} {s:?} times {k}: {one} {}", scaled * k);
    });
}

#[test]
fn units_do_not_matter() {
    // Values with the unit of a stress, or of a stress times a length.
    const WITH_UNIT: [&str; 10] = [
        ABAQUS_SIG_BIAX, AUTODESK_SIG_BIAX, AUTODESK_R23, ROTEM_EM, ROTEM_RMC, ROTEM_RMT, LS_DYNA_CAMANHO_G1C,
        LS_DYNA_CAMANHO_G2C, ANSYS_LARC03_G1C, ANSYS_LARC03_G2C,
    ];
    for_all(200, |id, c, m, ctx, s, _| {
        let k = 1.0e-3;
        let mut gpa = m.clone();
        for v in [&mut gpa.e_par, &mut gpa.e_nor, &mut gpa.g, &mut gpa.r_par_ten, &mut gpa.r_par_com, &mut gpa.r_nor_ten, &mut gpa.r_nor_com, &mut gpa.r_shear] {
            *v *= k;
        }
        for (key, value) in gpa.additional_values.iter_mut().filter(|(key, _)| WITH_UNIT.contains(&key.as_str())) {
            assert!(*value >= 0.0, "{key}");
            *value *= k;
        }
        let scaled = StressStrainState { stress: s.stress.map(|v| v * k), strain: s.strain };
        let (a, b) = (factor(c, m, ctx, s), factor(c, &gpa, ctx, &scaled));
        assert!(close(a, b, 1e-9), "{id} {s:?}: {a} MPa, {b} GPa");
    });
}

#[test]
fn the_sign_of_the_shear_does_not_matter() {
    for_all(200, |id, c, m, ctx, s, _| {
        let mut mirrored = *s;
        mirrored.stress[2] = -s.stress[2];
        mirrored.strain[2] = -s.strain[2];
        let (a, b) = (factor(c, m, ctx, s), factor(c, m, ctx, &mirrored));
        assert!(close(a, b, 1e-12), "{id} {s:?}: {a} {b}");
    });
}

#[test]
fn the_load_factor_beside_a_constant_part_leads_onto_the_surface() {
    let none = StressStrainState { stress: [0.0; 3], strain: [0.0; 3] };
    for_all(200, |id, c, m, ctx, s, random| {
        let plain = c.reserve_factor(m, Some(ctx), s).unwrap();
        let without = c.load_factor(m, Some(ctx), &none, s).unwrap();
        assert!(close(plain.minimal_reserve_factor, without.minimal_reserve_factor, 1e-9), "{id} {s:?}");

        let constant = times(&random_state(random, m), 0.3);
        let k = c.load_factor(m, Some(ctx), &constant, s).unwrap().minimal_reserve_factor;
        let at = |k: f64| StressStrainState {
            stress: std::array::from_fn(|i| constant.stress[i] + k * s.stress[i]),
            strain: std::array::from_fn(|i| constant.strain[i] + k * s.strain[i]),
        };
        if factor(c, m, ctx, &constant) <= 1.0 {
            assert_eq!(k, 0.0, "{id}: the constant part alone fails the ply");
        } else if k.is_finite() {
            // Just inside is intact, just outside is not. A criterion may jump
            // there, so its value at the point itself says nothing.
            let (inside, outside) = (factor(c, m, ctx, &at(k * (1.0 - 1e-6))), factor(c, m, ctx, &at(k * (1.0 + 1e-6))));
            assert!(inside > 1.0 - 1e-9 && outside < 1.0 + 1e-9, "{id} {s:?} beside {constant:?}: {k} gives {inside} {outside}");
        }
    });
}

/// Zeros, infinities, NaN and overflow in every place at once: an answer or an
/// error, never a panic, and never a NaN that does not say why.
#[test]
fn extreme_input_gives_a_factor_or_a_reason() {
    let start = Instant::now();
    let mut answers = 0;
    for_all(3000, |id, c, m, ctx, s, random| {
        let mut m = m.clone();
        let mut s = *s;
        let mut constant = StressStrainState { stress: [0.0; 3], strain: [0.0; 3] };
        for _ in 0..=random.index(3) {
            let value = random.extreme();
            match random.index(5) {
                0 => s.stress[random.index(3)] = value,
                1 => s.strain[random.index(3)] = value,
                2 => constant.stress[random.index(3)] = value,
                3 => {
                    let fields = [&mut m.r_par_ten, &mut m.r_par_com, &mut m.r_nor_ten, &mut m.r_nor_com, &mut m.r_shear, &mut m.e_par, &mut m.e_nor, &mut m.g, &mut m.nue12];
                    let i = random.index(fields.len());
                    *fields.into_iter().nth(i).unwrap() = value;
                }
                _ => {
                    if let Some(key) = c.parameters().first() {
                        m.additional_values.insert(key.to_string(), value);
                    }
                }
            }
        }
        for result in [c.reserve_factor(&m, Some(ctx), &s), c.reserve_factor(&m, None, &s), c.load_factor(&m, Some(ctx), &constant, &s)] {
            let Ok(result) = result else { continue };
            let rf = result.minimal_reserve_factor;
            answers += 1;
            assert!(rf.is_nan() || rf >= 0.0, "{id}: negative factor {rf} {s:?} {m:?}");
            assert!(!rf.is_nan() || result.note.is_some(), "{id}: NaN without a reason {s:?} {m:?}");
            let input_is_nan = s.stress.iter().any(|v| v.is_nan());
            let strain_only = id == MAX_STRAIN_ID || id == MAYES_ID;
            // A NaN stress a criterion looks at must not come out as safe.
            if input_is_nan && !strain_only && id != FIBRE_FAILURE_ID && id != SUN_ID {
                assert!(rf.is_nan(), "{id} {s:?}: NaN stress gives {rf}");
            }
        }
    });
    assert!(answers > 10_000);
    assert!(start.elapsed().as_secs() < 30, "took {:?}", start.elapsed());
}

/// The laminate's failure body computed in pieces is the same as in one go,
/// and its points really are where the laminate fails first.
#[test]
fn failure_bodies_can_be_computed_in_pieces() {
    let registry = default_criterion_registry();
    let mut ids: Vec<String> = registry.keys().filter(|id| *id != VON_MISES_ID && *id != TRESCA_ID).cloned().collect();
    ids.sort(); // the seeds stand for the same laminates every time
    for seed in 0..40 {
        let mut random = Random::new(seed);
        let materials = HashMap::from([("m".to_string(), random.material("m"))]);
        let mut laminate = Laminate::new("l", "l");
        laminate.symmetric = random.chance(2);
        for i in 0..1 + random.index(4) {
            let mut layer = Layer::new(format!("{i}"), "", "m", random.within(-90.0, 90.0), 0.2);
            layer.criterion_id = Some(ids[random.index(ids.len())].clone());
            laminate.layers.push(layer);
        }
        let kind = if random.chance(2) { LaminateFailureKind::Final } else { LaminateFailureKind::FirstPly };
        let input = LaminateEnvelopeInput { kind, alpha_steps: 8, beta_steps: 12 };
        let whole = laminate_envelope(&laminate, &materials, &registry, &input).unwrap();
        let rows = laminate_envelope_row_count(&input).unwrap();
        let cut = random.index(rows);
        let mut points = laminate_envelope_rows(&laminate, &materials, &registry, &input, 0..cut).unwrap();
        points.extend(laminate_envelope_rows(&laminate, &materials, &registry, &input, cut..rows).unwrap());
        let assembled = assemble_laminate_envelope(points, &input).unwrap();
        assert_eq!(format!("{assembled:?}"), format!("{whole:?}"), "seed {seed}");

        if kind == LaminateFailureKind::FirstPly {
            for load in whole.points.iter().flatten().filter_map(|p| p.load) {
                let ray = laminate_rf_along(&laminate, &materials, &registry, kind, load).unwrap();
                assert!(close(ray.rf, 1.0, 1e-9), "seed {seed}: {load:?} has a factor of {}", ray.rf);
            }
        }
    }
}

/// A material's body has a point only where it is finite, and all of them lie
/// on the surface.
#[test]
fn material_bodies_consist_of_surface_points() {
    let mut random = Random::new(5);
    let material = random.material("m");
    for (id, criterion) in criteria() {
        let Ok(body) = failure_envelope(criterion.as_ref(), &material, 0.4) else { continue };
        for point in body.points.iter().flatten().flatten() {
            assert!(point.iter().all(|v| v.is_finite()), "{id}: {point:?}");
            let ctx = LayerContext { angle_deg: 0.0, embedded: false, embedded_thickness: 0.0 };
            let rf = factor(criterion.as_ref(), &material, &ctx, &state(&material, *point));
            assert!(close(rf, 1.0, 1e-6), "{id} {point:?}: {rf}");
        }
    }
}

// ---- where a stress changes its sign ----

/// A zero has a sign too: -1 times 0 is -0, which passes for a tension, and a
/// strength divided by it is an infinity below 0.
#[test]
fn the_sign_of_a_zero_does_not_count() {
    let mut random = Random::new(1);
    let material = random.material("m");
    let ctx = LayerContext { angle_deg: 0.0, embedded: false, embedded_thickness: 0.0 };
    const VALUES: [f64; 4] = [0.0, -0.0, 25.0, -25.0];
    for (id, criterion) in criteria() {
        for parallel in VALUES {
            for normal in VALUES {
                for shear in VALUES {
                    let stress = [parallel, normal, shear];
                    let plain = stress.map(|s| if s == 0.0 { 0.0 } else { s });
                    let answer = |stress| criterion.reserve_factor(&material, Some(&ctx), &state(&material, stress)).unwrap();
                    let (got, expected) = (answer(stress), answer(plain));
                    assert_eq!(
                        (got.minimal_reserve_factor.to_bits(), got.failure_name),
                        (expected.minimal_reserve_factor.to_bits(), expected.failure_name),
                        "{id}: {stress:?}"
                    );
                    // The same as the constant part of a load.
                    let load = state(&material, [10.0, 5.0, 5.0]);
                    let beside = |stress| {
                        let constant = state(&material, stress);
                        criterion.load_factor(&material, Some(&ctx), &constant, &load).unwrap().minimal_reserve_factor
                    };
                    assert_eq!(beside(stress).to_bits(), beside(plain).to_bits(), "{id}: {stress:?} constant");
                }
            }
        }
    }
}

const METAL: [&str; 2] = ["vonMises", "Tresca"];

/// The Java name of a criterion without its package.
fn java_name(id: &str) -> &'static str {
    elamx_core::project::naming::criterion_to_java(id).unwrap().rsplit('.').next().unwrap()
}

/// eLamX's own values for stresses that are 0 or a rounding error away from
/// it. `rf_ohne_regel` is what the bare formula gives.
#[test]
fn a_stress_of_about_zero_counts_as_in_elamx() {
    let criteria: HashMap<&str, Box<dyn Criterion>> = criteria().into_iter().map(|(id, c)| (java_name(&id), c)).collect();
    let mut rows = 0;
    for line in include_str!("golden/java/sign_change_java.csv").lines().skip(1) {
        let words: Vec<&str> = line.split(';').collect();
        let v: Vec<f64> = words[1..].iter().map(|w| w.replace("Infinity", "inf").parse().unwrap()).collect();
        let metal = METAL.contains(&words[0]);
        let mut m = if metal {
            Material::new("m", "M", 70_000.0, 70_000.0, 0.3, 70_000.0 / 2.6, 0.0)
        } else {
            Material::new("m", "M", 141_000.0, 9_340.0, 0.35, 4_500.0, 0.0)
        };
        (m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) =
            if metal { (300.0, 300.0, 300.0, 300.0, 170.0) } else { (2080.0, 1250.0, v[0], v[1], v[2]) };
        m.additional_values = default_additional_values();
        let rf = criteria[words[0]].reserve_factor(&m, None, &state(&m, [v[3], v[4], v[5]])).unwrap().minimal_reserve_factor;
        let expected = v[6];
        assert!(rf == expected || (rf - expected).abs() <= 1e-9 * expected.abs(), "{line}: {rf}");
        rows += 1;
    }
    assert_eq!(rows, 2340);
}

/// Noise as the laminate analysis leaves it does not move a reserve factor,
/// whatever the strengths: with Hashin the jump is there only where the
/// transverse compressive strength is more than twice the shear strength.
#[test]
fn rounding_does_not_decide_about_a_reserve_factor() {
    for (id, criterion) in criteria() {
        for seed in 0..3000 {
            let mut random = Random::new(seed);
            let mut m = random.material("m");
            if METAL.contains(&java_name(&id)) {
                (m.e_nor, m.nue12, m.g) = (m.e_par, 0.3, m.e_par / 2.6);
            }
            // Every pattern of stresses that are 0 and others.
            let pattern = seed % 7 + 1;
            let size = [m.r_par_com, m.r_nor_ten, m.r_shear];
            let stress: [f64; 3] = std::array::from_fn(|i| if (pattern >> i) & 1 == 1 { random.within(-1.5, 1.5) * size[i] } else { 0.0 });
            let noise = 1e-12 * stress.iter().fold(0.0, |a: f64, b| a.max(b.abs()));
            let moved = stress.map(|s| s + noise * random.within(-1.0, 1.0));
            let rf = |s| criterion.reserve_factor(&m, None, &state(&m, s)).unwrap().minimal_reserve_factor;
            let (a, b) = (rf(stress), rf(moved));
            assert!(a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-6 * a, "{id}, seed {seed}: {stress:?} {a}, {moved:?} {b}");
        }
    }
}
