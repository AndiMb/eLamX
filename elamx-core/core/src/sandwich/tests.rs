//! Checks against laminate theory and hand formulas, and with extreme input.
//! Reference: eLamX2/Sandwich/test/unit/src/de/elamx/sandwich/SandwichCalculatorTest.java

use super::face::Face;
use super::*;
use crate::clt::{CltLaminate, LayerPosition};
use crate::failure::{default_additional_values, default_criterion_registry, PUCK_ID};
use crate::model::{Laminate, Layer, Material};
use std::collections::HashMap;

const STRENGTH: f64 = 200.0;
const E: f64 = 70000.0;
const NUE: f64 = 0.3;

fn strengths(mut m: Material, parallel: f64, normal: f64, shear: f64) -> Material {
    (m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) = (parallel, parallel, normal, normal, shear);
    m.additional_values = default_additional_values();
    m
}

fn materials() -> HashMap<String, Material> {
    let metal = strengths(Material::new("iso", "Sheet", E, E, NUE, E / 2.0 / (1.0 + NUE), 2.7e-9), STRENGTH, STRENGTH, STRENGTH / 3f64.sqrt());
    let carbon = strengths(Material::new("cfk", "CFRP", 140000.0, 9000.0, 0.3, 4600.0, 1.6e-9), 1500.0, 50.0, 70.0);
    [metal, carbon].map(|m| (m.id.clone(), m)).into()
}

fn laminate(material: &str, thickness: f64, angles: &[f64]) -> Laminate {
    let mut l = Laminate::new("l", "l");
    for (i, angle) in angles.iter().enumerate() {
        let mut layer = Layer::new(i.to_string(), i.to_string(), material, *angle, thickness);
        layer.criterion_id = Some(PUCK_ID.to_string());
        l.layers.push(layer);
    }
    l
}

fn request(upper: Laminate) -> SandwichRequest {
    let input = SandwichInput { pressure: 0.0, mesh: SandwichMesh::Coarse, ..Default::default() };
    SandwichRequest { input, upper, lower: None, materials: materials() }
}

fn set_core(input: &mut SandwichInput, id: &str) {
    let template = CORE_TEMPLATES.iter().find(|t| t.id == id).unwrap();
    for (name, value) in template.values {
        (SANDWICH_VALUES.iter().find(|v| v.name == name).unwrap().set)(input, value);
    }
}

fn run(request: &SandwichRequest) -> SandwichSolution {
    calculate(request, &mut |_| true).unwrap()
}

fn reserve(s: &SandwichSolution, check: SandwichCheck) -> f64 {
    s.summary.reserves.iter().find(|r| r.check == check).unwrap().value.unwrap_or(f64::INFINITY)
}

fn close(message: &str, expected: f64, found: f64, tolerance: f64) {
    assert!((expected - found).abs() <= tolerance, "{message}: expected {expected}, found {found}");
}

/// The first ply lies on top, as in laminate theory.
#[test]
fn face_stiffness_matches_laminate_theory() {
    let materials = materials();
    let l = laminate("cfk", 0.25, &[0.0, 30.0, 90.0]);
    let clt = CltLaminate::new(&l, &materials).unwrap();
    let face = Face::new(&l, &materials, false).unwrap();
    let mirrored = Face::new(&l, &materials, true).unwrap();
    for i in 0..3 {
        for j in 0..3 {
            close("A", clt.a_matrix()[i][j], face.a[i][j], 1e-6);
            close("B", clt.b_matrix()[i][j], face.b[i][j], 1e-6);
            close("D", clt.d_matrix()[i][j], face.d[i][j], 1e-6);
            close("mirrored", -face.b[i][j], mirrored.b[i][j], 1e-6);
        }
    }
    assert!(face.b[0][0].abs() > 100.0);
}

/// Loads in the plane: the reserve factors of a laminate with the core as a ply.
#[test]
fn membrane_loads_match_laminate_theory() {
    let mut r = request(laminate("cfk", 0.25, &[0.0, 45.0, -45.0, 90.0]));
    let n = [-60.0, 25.0, 15.0];
    (r.input.nx, r.input.ny, r.input.nxy) = (n[0], n[1], n[2]);
    let result = run(&r);

    let mut materials = materials();
    materials.insert("core".into(), Material::new("core", "core", 70.0, 70.0, 0.3, 20.0, 0.0));
    let mut whole = laminate("cfk", 0.25, &[0.0, 45.0, -45.0, 90.0]);
    whole.layers.push(Layer::new("core", "core", "core", 0.0, 10.0));
    whole.symmetric = true;
    let reference = CltLaminate::new(&whole, &materials).unwrap();
    let mut strain = [0.0; 6];
    for (i, strain) in strain.iter_mut().take(3).enumerate() {
        *strain = (0..3).map(|j| reference.abd_inv_matrix()[i][j] * n[j]).sum();
    }
    let puck = &default_criterion_registry()[PUCK_ID];
    let expected = reference
        .layers()
        .iter()
        .filter(|l| l.material_id() != "core")
        .map(|l| {
            let state = l.stress_state(&strain, 0.0, 0.0, LayerPosition::Middle, false).0;
            puck.reserve_factor(&materials["cfk"], None, &state).unwrap().minimal_reserve_factor
        })
        .fold(f64::INFINITY, f64::min);
    close("top", expected, reserve(&result, SandwichCheck::FaceTop), 1e-6 * expected);
    close("bottom", expected, reserve(&result, SandwichCheck::FaceBottom), 1e-6 * expected);
    assert_eq!(f64::INFINITY, reserve(&result, SandwichCheck::CoreShear));
    assert_eq!(0.0, result.summary.deflection);
    close("mass", 2.0 * 1.6e-9 + 20.0 * 6.0e-11, result.summary.area_weight, 1e-15);
}

/// Four-point bending: M/(d t) between the loads, shear Q/d outside.
#[test]
fn four_point_bending() {
    let (b, force, d, span, load_span) = (60.0, 400.0, 21.0, 400.0, 200.0);
    let mut r = request(laminate("iso", 1.0, &[0.0]));
    r.input = SandwichInput {
        structure: SandwichStructure::Bending,
        mesh: SandwichMesh::Medium,
        width: b,
        support_span: span,
        load_span,
        force,
        core_shear_l: 1.0,
        ..r.input
    };
    let result = run(&r);

    let bending = E * (d * d / 2.0 + 1.0 / 6.0) + 70.0 * 20f64.powi(3) / 12.0;
    let shear = 20.0 * d * d / 20.0;
    let a = (span - load_span) / 2.0;
    let line = force / 2.0 / b;
    let deflection: f64 = -(line * a * (3.0 * span * span - 4.0 * a * a) / 24.0 / bending + line * a / shear);
    close("deflection", deflection, result.summary.deflection, 0.04 * deflection.abs());

    let ny = result.y.len() - 1;
    let stress = line * a / d;
    let field = |part: usize, i: usize| result.fields[part][i * ny + ny.div_ceil(2)];
    // The largest stress in the thin face is only a little above the mean
    close("face", STRENGTH / stress, field(0, result.x.len() / 2), 0.1 * STRENGTH / stress);
    let quarter = result.x.iter().position(|x| *x >= -(span + load_span) / 4.0).unwrap();
    close("core", d / line, field(1, quarter), 0.05 * d / line);
    // The core is compressed under the loads; the face spreads the pressure
    let crushing = 0.9 / (force / 2.0 / (b * 10.0));
    let normal = reserve(&result, SandwichCheck::CoreNormal);
    assert!(normal > crushing && normal < 3.0 * crushing);
    assert!(result.summary.reserves.iter().all(|r| r.check != SandwichCheck::Buckling));
}

/// Buckling, wrinkling and dimpling under plain compression.
#[test]
fn stability_of_a_compressed_plate() {
    let t = 0.5;
    let mut r = request(laminate("iso", t, &[0.0]));
    set_core(&mut r.input, "aluminium_honeycomb");
    r.input.nx = -100.0;
    let result = run(&r);
    let stress = 100.0 / (2.0 * t + 0.1 * 20.0 / E);
    let plate = E / (1.0 - NUE * NUE);
    close("dimpling", 2.0 * plate * (t / 4.8f64).powi(2) / stress, reserve(&result, SandwichCheck::DimplingTop), 1e-3 * plate / stress);
    let honeycomb = (plate * 1000.0 * t / 20.0).sqrt() / stress;
    close("formula", 0.33 * honeycomb, reserve(&result, SandwichCheck::WrinklingFormulaTop), 1e-3 * honeycomb);
    // The ideal structure wrinkles later
    let wrinkling = reserve(&result, SandwichCheck::WrinklingTop);
    close("strip", 0.82 * honeycomb, wrinkling, 0.06 * honeycomb);
    close("both faces", wrinkling, reserve(&result, SandwichCheck::WrinklingBottom), 1e-3 * honeycomb);
    assert!(reserve(&result, SandwichCheck::Buckling) > 1.0);
    assert_eq!(result.summary.warnings, []);
    assert_eq!(result.summary.eigenvalues[0], reserve(&result, SandwichCheck::Buckling));
}

/// Foam: Hoff with 0.5; the ideal structure lies at about 0.9.
#[test]
fn wrinkling_on_foam() {
    let t = 0.5;
    let mut r = request(laminate("iso", t, &[0.0]));
    (r.input.nx, r.input.core_thickness) = (-100.0, 40.0);
    let result = run(&r);
    let stress = 100.0 / (2.0 * t + 70.0 * 40.0 / E);
    let hoff = (E / (1.0 - NUE * NUE) * 70.0 * 20.0).cbrt() / stress;
    close("formula", 0.5 * hoff, reserve(&result, SandwichCheck::WrinklingFormulaTop), 1e-3 * hoff);
    let factor = reserve(&result, SandwichCheck::WrinklingTop) / hoff;
    assert!(factor > 0.75 && factor < 1.0, "{factor}");
    assert!(result.summary.reserves.iter().all(|r| r.check != SandwichCheck::DimplingTop));
}

/// Load, plies and core turned by 90 degrees: the same results.
#[test]
fn wrinkling_does_not_depend_on_the_axes() {
    let mut r = request(laminate("cfk", 0.125, &[0.0, 45.0, -45.0]));
    set_core(&mut r.input, "aluminium_honeycomb");
    (r.input.length, r.input.width, r.input.nx) = (400.0, 400.0, -100.0);
    let first = run(&r);
    r.upper = laminate("cfk", 0.125, &[90.0, -45.0, 45.0]);
    (r.input.nx, r.input.ny, r.input.core_angle) = (0.0, -100.0, 90.0);
    let second = run(&r);
    for f in &first.summary.reserves {
        let value = reserve(&first, f.check);
        assert!(value == reserve(&second, f.check) || (value / reserve(&second, f.check) - 1.0).abs() < 1e-3, "{:?}", f.check);
    }
}

/// The mirrored face is a laminate of its own in the opposite order.
#[test]
fn own_laminate_for_the_lower_face() {
    let mut r = request(laminate("cfk", 0.25, &[0.0, 45.0]));
    r.input.pressure = 0.005;
    let mirrored = run(&r);
    r.lower = Some(laminate("cfk", 0.25, &[45.0, 0.0]));
    let own = run(&r);
    r.lower = Some(laminate("cfk", 0.25, &[0.0, 45.0]));
    let other = run(&r);
    let bottom = |s: &SandwichSolution| reserve(s, SandwichCheck::FaceBottom);
    assert!(mirrored.summary.deflection > 0.0);
    close("deflection", mirrored.summary.deflection, own.summary.deflection, 1e-9);
    close("reserve", bottom(&mirrored), bottom(&own), 1e-6);
    assert!((bottom(&mirrored) - bottom(&other)).abs() > 1e-3);
}

#[test]
fn without_load_nothing_is_critical() {
    let result = run(&request(laminate("iso", 1.0, &[0.0])));
    assert_eq!(result.summary.critical, None);
    assert_eq!(result.summary.deflection, 0.0);
    assert!(result.summary.reserves.iter().all(|r| r.value.is_none()));
}

#[test]
fn missing_strength_is_reported() {
    let mut r = request(laminate("iso", 1.0, &[0.0]));
    r.materials.get_mut("iso").unwrap().r_shear = 0.0;
    r.input.pressure = 0.01;
    let result = run(&r);
    assert!(result.summary.reserves.iter().all(|r| r.check != SandwichCheck::FaceTop));
    let warning = |check| SandwichWarning::MissingStrength { check, material: "Sheet".into(), missing: vec!["r_shear".into()] };
    assert_eq!(result.summary.warnings, [warning(SandwichCheck::FaceTop), warning(SandwichCheck::FaceBottom)]);
    assert!(result.fields[2][0].is_nan());
    assert_eq!(result.summary.critical, Some(SandwichCheck::CoreShear));
}

/// A ply has to satisfy all its criteria, not only the one eLamX knows.
#[test]
fn further_criteria_count() {
    let mut r = request(laminate("cfk", 0.25, &[0.0, 45.0]));
    r.input.pressure = 0.01;
    let one = run(&r);
    let mut other = r.clone();
    other.upper.layers.iter_mut().for_each(|l| l.criterion_id = Some("tsai_wu".into()));
    let other = run(&other);
    r.upper.layers.iter_mut().for_each(|l| l.extra_criteria = vec!["tsai_wu".into()]);
    let both = run(&r);
    let top = |s: &SandwichSolution| reserve(s, SandwichCheck::FaceTop);
    assert!(top(&one) != top(&other));
    assert_eq!(top(&both), top(&one).min(top(&other)));
}

fn refused(request: &SandwichRequest) -> SandwichError {
    calculate(request, &mut |_| true).err().expect("refused")
}

#[test]
fn impossible_input_is_refused() {
    let mut r = request(laminate("iso", 1.0, &[0.0]));
    r.input.edges[1..].fill(EdgeSupport::Free);
    assert_eq!(refused(&r), SandwichError::Support);
    r.input.edges[0] = EdgeSupport::Clamped;
    assert_eq!(r.input.check(), Ok(()));
    r.input.core_nulw = 5.0;
    assert_eq!(refused(&r), SandwichError::Material);
    r.input.structure = SandwichStructure::Bending;
    r.input.support_span = 495.0;
    assert_eq!(refused(&r), SandwichError::Span);
    r.input.support_span = 400.0;
    r.input.load_span = 5.0;
    assert_eq!(refused(&r), SandwichError::LoadSpan);
    for value in SANDWICH_VALUES {
        for bad in [f64::NAN, f64::INFINITY] {
            let mut input = SandwichInput::default();
            (value.set)(&mut input, bad);
            assert_eq!(input.check(), Err(SandwichError::Value { field: value.name.into() }));
        }
    }
    r = request(laminate("iso", 1.0, &[]));
    assert_eq!(refused(&r), SandwichError::NoLayers);
    r = request(laminate("nothing", 1.0, &[0.0]));
    assert_eq!(refused(&r), SandwichError::MissingMaterial { material: "nothing".into() });
    r = request(laminate("iso", 0.0, &[0.0]));
    assert_eq!(refused(&r), SandwichError::Value { field: "layer".into() });
    // A specimen a million times as long as its span
    r = request(laminate("iso", 1.0, &[0.0]));
    r.input = SandwichInput { structure: SandwichStructure::Bending, length: 1e9, ..r.input };
    assert_eq!(refused(&r), SandwichError::Memory);
}

/// Loads that only pull: a factor on the safe side or none at all, and the other
/// checks are there all the same.
#[test]
fn tension_does_not_stop_the_other_checks() {
    let mut r = request(laminate("cfk", 0.25, &[0.0, 45.0]));
    r.input.nx = 50.0;
    r.input.pressure = 0.01;
    let result = run(&r);
    assert!(reserve(&result, SandwichCheck::FaceTop).is_finite());
    let buckling = result.summary.reserves.iter().find(|r| r.check == SandwichCheck::Buckling);
    assert!(buckling.unwrap().value.is_none_or(|v| v > 1e3), "{:?}", result.summary);
    // The shape that goes with such a factor is all short waves
    assert!(result.summary.warnings.iter().all(|w| *w == SandwichWarning::CoarseMesh), "{:?}", result.summary);
}

#[test]
fn progress_rises_and_cancels() {
    let mut r = request(laminate("iso", 1.0, &[0.0]));
    r.input.nx = -1.0;
    let mut steps = Vec::new();
    calculate(&r, &mut |part| {
        steps.push(part);
        true
    })
    .unwrap();
    assert!(steps.len() > 20 && steps.windows(2).all(|p| p[1] >= p[0]), "{steps:?}");
    assert!(steps[0] >= 0.0 && *steps.last().unwrap() <= 1.0);
    // At any of these it can stop
    for stop in [0, steps.len() / 3, steps.len() / 2, steps.len() - 1] {
        let mut calls = 0;
        let result = calculate(&r, &mut |_| {
            calls += 1;
            calls <= stop
        });
        assert_eq!(result.err(), Some(SandwichError::Cancelled));
        assert_eq!(calls, stop + 1);
    }
}

/// Every number far from what is usual, alone and together: a result with finite
/// numbers or a reason, never a panic.
#[test]
fn extreme_input_ends_cleanly() {
    let mut state = 20261229u64;
    let mut random = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut good = 0;
    for k in 0..220 {
        let mut r = request(laminate(if k % 2 == 0 { "iso" } else { "cfk" }, 10f64.powf(6.0 * random() - 4.0), &[0.0, 30.0]));
        r.input.structure = if k % 3 == 0 { SandwichStructure::Bending } else { SandwichStructure::Plate };
        (r.input.nx, r.input.pressure) = (-10.0, 0.01);
        for value in SANDWICH_VALUES {
            if random() < 0.15 {
                let mut v = 10f64.powf(if k % 7 == 0 { 300.0 * (random() - 0.5) } else { 10.0 * random() - 5.0 });
                if random() < 0.3 {
                    v = -v;
                }
                (value.set)(&mut r.input, v);
            }
        }
        match calculate(&r, &mut |_| true) {
            Ok(s) => {
                good += 1;
                let finite = |v: &[f64]| v.iter().all(|v| v.is_finite());
                assert!(s.summary.deflection.is_finite() && finite(&s.output.displacement) && finite(&s.summary.eigenvalues), "{:?}", r.input);
                assert!(s.summary.reserves.iter().all(|r| r.value.is_none_or(|v| v.is_finite() && v >= 0.0)), "{:?}\n{:?}", r.input, s.summary);
            }
            Err(error) => assert!(error != SandwichError::Cancelled, "{error}"),
        }
    }
    assert!(good > 40, "{good}");
}

#[test]
fn raw_data_holds_everything() {
    let mut r = request(laminate("iso", 1.0, &[0.0]));
    (r.input.nx, r.input.pressure) = (-1.0, 0.01);
    let s = run(&r);
    let options = crate::raw::RawOptions { matrices: true, eigenvectors: true };
    let raw = raw_data("sandwich", &r, &s, &options);
    let ids: Vec<&str> = raw.quantities.iter().map(|q| q.id.as_str()).collect();
    for id in ["nodes", "elements", "load", "displacement", "reaction", "face_strain", "core_stress", "field_reserve", "eigenvalues", "modes", "wrinkling_strip"] {
        assert!(ids.contains(&format!("sandwich.{id}").as_str()), "{id} {ids:?}");
    }
    // The supports carry the pressure
    let sum: f64 = raw.quantities.iter().find(|q| q.id == "sandwich.reaction").unwrap().values.as_chunks::<3>().0.iter().map(|f| f[2].0).sum();
    close("reactions", -0.01 * 500.0 * 300.0, sum, 1e-3);
    assert!(raw.notes.iter().any(|n| n.en.contains("stiffness matrix is missing")));
}

/// The kernel holds a specimen at three corners of its overhang. What is shown
/// must count from the supports instead, as the deflection of the summary does.
#[test]
fn a_specimen_rests_on_its_supports() {
    // Not symmetric to the middle in y: the faces couple bending and twisting
    let mut r = request(laminate("cfk", 0.25, &[30.0, 0.0]));
    r.input = SandwichInput {
        structure: SandwichStructure::Bending,
        mesh: SandwichMesh::Coarse,
        width: 60.0,
        support_span: 400.0,
        load_span: 200.0,
        force: 600.0,
        ..r.input
    };
    let s = run(&r);
    let (nx, ny) = (s.x.len(), s.y.len());
    let deflection = s.summary.deflection;
    let w = |i: usize, j: usize| s.output.displacement[((nx + i) * ny + j) * 3 + 2];
    let at = |x: f64| s.x.iter().position(|v| (v - x).abs() < 1e-9).unwrap();
    let (left, centre, right) = (at(-200.0), at(0.0), at(200.0));
    for i in [left, right] {
        close("support", 0.0, w(i, ny / 2), 1e-9 * deflection.abs());
    }
    close("same reference", deflection, w(centre, ny / 2), 1e-9 * deflection.abs());
    close("no tilt", 0.0, w(left, ny - 1) - w(left, 0) + w(right, ny - 1) - w(right, 0), 1e-9 * deflection.abs());

    // The nodes of the raw data move with it
    let raw = &s.output.raw;
    let nodes: Vec<_> = raw.nodes.as_chunks::<3>().0.iter().zip(raw.displacement.as_chunks::<3>().0).collect();
    let node = |x: f64, y: f64, z: f64| *nodes.iter().find(|(p, _)| (p[0] - x).abs() + (p[1] - y).abs() + (p[2] - z).abs() < 1e-9).unwrap().1;
    close("node", 0.0, node(-200.0, 0.0, 0.0)[2], 1e-9 * deflection.abs());
    close("node", deflection, node(0.0, 0.0, 0.0)[2], 1e-9 * deflection.abs());
}

/// The supports of a specimen are pressures in the model, but not loads.
#[test]
fn the_supports_of_a_specimen_carry_the_load() {
    for (load_span, force) in [(200.0, 600.0), (0.0, -250.0)] {
        let mut r = request(laminate("iso", 1.0, &[0.0]));
        r.input = SandwichInput { structure: SandwichStructure::Bending, width: 60.0, support_span: 400.0, load_span, force, ..r.input };
        let raw = &run(&r).output.raw;
        let sum = |forces: &[f64], left: bool| -> f64 {
            let all = raw.nodes.as_chunks::<3>().0.iter().zip(forces.as_chunks::<3>().0);
            all.filter(|(p, _)| (p[0] < 0.0) == left).map(|(_, f)| f[2]).sum()
        };
        for left in [true, false] {
            close("support", force / 2.0, sum(&raw.reaction, left), 1e-6 * f64::abs(force));
        }
        close("load", -force, sum(&raw.load, true) + sum(&raw.load, false), 1e-6 * f64::abs(force));
    }
}
