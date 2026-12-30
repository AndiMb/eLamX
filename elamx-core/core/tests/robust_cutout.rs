//! Holes, spring-in and decks over random and hostile inputs: an answer that
//! satisfies the equations it stands for, or an error that says why not.

#[path = "common/random_project.rs"]
mod random;

use elamx_core::clt::CltLaminate;
use elamx_core::cutout::{calculate, CutoutError, CutoutGeometry, CutoutInput, MAX_VALUES};
use elamx_core::export::{export, AnsysLayout, ExportOptions, ExportTarget, LsDynaCard, NastranFormat};
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::raw_misc;
use elamx_core::spring_in::{self, SpringInInput, SpringInModel};
use random::Random;
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn materials(r: &mut Random) -> HashMap<String, Material> {
    (0..3).map(|i| (i.to_string(), random::material(r, i.to_string()))).collect()
}

fn stack(r: &mut Random, symmetric: bool) -> Laminate {
    let mut l = Laminate::new("l", "L");
    l.symmetric = symmetric;
    for i in 0..1 + r.below(6) {
        let angle = r.pick(&[0.0, 45.0, -45.0, 90.0, 30.0, 12.5]);
        l.layers.push(Layer::new(format!("{i}"), "", r.below(3).to_string(), angle, r.between(0.05, 0.5)));
    }
    l
}

fn geometry(r: &mut Random) -> CutoutGeometry {
    let a = r.between(0.5, 30.0);
    let b = a * r.between(0.4, 2.5);
    match r.below(4) {
        0 => CutoutGeometry::Circular { a },
        1 => CutoutGeometry::Elliptical { a, b },
        2 => CutoutGeometry::Square { a, terms: 1 + r.below(8) },
        _ => CutoutGeometry::Rectangular { a, b, terms: 1 + r.below(8) },
    }
}

fn input(r: &mut Random) -> CutoutInput {
    let mut load = || if r.yes() { r.between(-300.0, 300.0) } else { 0.0 };
    let [n_x, n_y, n_xy, m_x, m_y, m_xy] = std::array::from_fn(|_| load());
    CutoutInput { geometry: geometry(r), n_x, n_y, n_xy, m_x, m_y, m_xy, values: 25, ..Default::default() }
}

fn resultants(plate: &CltLaminate, input: &CutoutInput) -> Vec<[f64; 6]> {
    calculate(plate, input)
        .unwrap()
        .points
        .iter()
        .map(|p| [p.n_x, p.n_y, p.n_xy, p.m_x, p.m_y, p.m_xy])
        .collect()
}

/// The free edge is checked inside; what is checked here is what the solution
/// has to do whatever the laminate: superpose, scale, ignore the hole's
/// absolute size, and turn by half a turn into itself.
#[test]
fn the_hole_superposes_and_scales() {
    let started = Instant::now();
    let mut solved = 0;
    for seed in 0..400 {
        let r = &mut Random::new(seed);
        let materials = materials(r);
        let symmetric = r.yes();
        let laminate = stack(r, symmetric);
        let plate = CltLaminate::new(&laminate, &materials).unwrap();
        let a = input(r);
        let mut b = input(r);
        b.geometry = a.geometry;
        let (ra, rb) = match (calculate(&plate, &a), calculate(&plate, &b)) {
            (Ok(_), Ok(_)) => (resultants(&plate, &a), resultants(&plate, &b)),
            // Refused is allowed, but only for a shape beyond its mapping.
            (e, _) => {
                assert!(
                    matches!(e, Err(CutoutError::AspectRatioTooLarge { .. })),
                    "Startwert {seed}: {e:?}"
                );
                continue;
            }
        };
        solved += 1;
        let factor = r.between(-3.0, 3.0);
        let sum = CutoutInput {
            n_x: a.n_x + factor * b.n_x,
            n_y: a.n_y + factor * b.n_y,
            n_xy: a.n_xy + factor * b.n_xy,
            m_x: a.m_x + factor * b.m_x,
            m_y: a.m_y + factor * b.m_y,
            m_xy: a.m_xy + factor * b.m_xy,
            ..a
        };
        let rs = resultants(&plate, &sum);
        let size = ra.iter().chain(&rb).flatten().fold(1.0_f64, |m, v| m.max(v.abs()));
        for (i, s) in rs.iter().enumerate() {
            for k in 0..6 {
                let expected = ra[i][k] + factor * rb[i][k];
                assert!((s[k] - expected).abs() < 1e-7 * size, "Startwert {seed}, Punkt {i}, {k}");
                // 25 points: the opposite one is twelve further.
                assert!((s[k] - rs[(i + 12) % 24][k]).abs() < 1e-7 * size, "Startwert {seed}: Gegenpunkt");
            }
        }

        let bigger = CutoutInput {
            geometry: match a.geometry {
                CutoutGeometry::Circular { a } => CutoutGeometry::Circular { a: a * 8.0 },
                CutoutGeometry::Elliptical { a, b } => CutoutGeometry::Elliptical { a: a * 8.0, b: b * 8.0 },
                CutoutGeometry::Square { a, terms } => CutoutGeometry::Square { a: a * 8.0, terms },
                CutoutGeometry::Rectangular { a, b, terms } => {
                    CutoutGeometry::Rectangular { a: a * 8.0, b: b * 8.0, terms }
                }
            },
            ..a
        };
        for (x, y) in ra.iter().flatten().zip(resultants(&plate, &bigger).iter().flatten()) {
            assert!((x - y).abs() < 1e-7 * size, "Startwert {seed}: Größe des Lochs");
        }

        let raw = raw_misc::cutout(&plate, &a).unwrap();
        assert!(raw.iter().flat_map(|q| &q.values).all(|v| v.0.is_finite()), "Startwert {seed}");
    }
    assert!(solved > 300, "{solved}");
    assert!(started.elapsed() < Duration::from_secs(30), "{:?}", started.elapsed());
}

/// Numbers no form would send, but a file or a script can.
#[test]
fn hostile_numbers_give_an_error_or_a_number() {
    let odd = [
        0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, 1e-300, f64::MIN_POSITIVE, 5e-324, 1e18,
    ];
    let mut refused = 0;
    for seed in 0..3000 {
        let r = &mut Random::new(seed);
        let mut materials = materials(r);
        let symmetric = r.yes();
        let mut laminate = stack(r, symmetric);
        let mut i = input(r);
        let mut spring = SpringInInput::default();
        for _ in 0..1 + r.below(2) {
            let x = r.pick(&odd);
            match r.below(14) {
                0 => i.n_x = x,
                1 => i.m_xy = x,
                2 => i.geometry = CutoutGeometry::Circular { a: x },
                3 => i.geometry = CutoutGeometry::Elliptical { a: 3.0, b: x },
                4 => i.geometry = CutoutGeometry::Rectangular { a: x, b: 2.0, terms: r.below(5) },
                5 => i.geometry = CutoutGeometry::Square { a: 2.0, terms: r.pick(&[0, 1, 1000, usize::MAX]) },
                6 => i.values = r.pick(&[0, 1, 2, 4, 5, MAX_VALUES, MAX_VALUES + 1, usize::MAX]),
                7 => materials.get_mut("0").unwrap().e_par = x,
                8 => materials.get_mut("0").unwrap().g = x,
                9 => materials.get_mut("1").unwrap().nue12 = x,
                10 => laminate.layers[0].thickness = x,
                11 => laminate.layers[0].set_angle(x),
                12 => {
                    spring.model =
                        SpringInModel::EnhancedRadford { eps_circumferential: x, eps_thickness: r.pick(&odd) }
                }
                _ => spring.alphat_thick = x,
            }
        }
        let options = ExportOptions { hygrothermal: true, strength: true };
        for target in [
            ExportTarget::Abaqus,
            ExportTarget::Ansys { layout: AnsysLayout::Section },
            ExportTarget::Nastran { format: NastranFormat::Small },
            ExportTarget::LsDyna { card: LsDynaCard::Mat58, mass: 1.0, length: 1.0, time: 1.0 },
        ] {
            if let Ok(deck) = export(&laminate, &materials, target, options) {
                let sound = materials.values().all(|m| {
                    [m.e_par, m.e_nor, m.nue12, m.g].iter().all(|v| v.is_finite())
                }) && laminate.layers.iter().all(|l| l.angle().is_finite());
                assert!(!sound || !deck.contains("NaN"), "Startwert {seed}, {target:?}:\n{deck}");
            }
        }
        let Ok(plate) = CltLaminate::new(&laminate, &materials) else {
            refused += 1;
            continue;
        };
        match calculate(&plate, &i) {
            Ok(result) => {
                for p in &result.points {
                    let all = [p.alpha, p.n_x, p.n_y, p.n_xy, p.m_x, p.m_y, p.m_xy, p.n_theta, p.m_theta];
                    assert!(all.iter().all(|v| v.is_finite()), "Startwert {seed}: {i:?} {p:?}");
                }
            }
            Err(e) => {
                assert!(!e.to_string().is_empty());
                refused += 1;
            }
        }
        if let Ok(result) = spring_in::calculate(&plate, &spring) {
            assert!(result.delta_angle.is_finite() && result.final_angle.is_finite(), "{spring:?}");
        }
    }
    assert!(refused > 200, "{refused}");
}
