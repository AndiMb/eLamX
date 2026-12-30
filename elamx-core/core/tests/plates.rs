//! The plate analyses against published and exact solutions, for both families
//! of shape functions. The values are those of eLamX's own LegendreTest,
//! PlateReferenceTest and UnsupportedPlateTest.

use elamx_core::clt::CltLaminate;
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::plate::*;
use std::collections::HashMap;
use std::f64::consts::PI;
use BoundaryCondition::*;

const E: f64 = 70000.0;
const NUE: f64 = 0.3;
const B: f64 = 200.0;
const RHO: f64 = 2.7e-9;

fn d_iso() -> f64 {
    E / 12.0 / (1.0 - NUE * NUE)
}

fn laminate(material: Material, symmetric: bool, thickness: f64, angles: &[f64]) -> CltLaminate {
    let mut laminate = Laminate::new("l", "l");
    laminate.symmetric = symmetric;
    for angle in angles {
        laminate.layers.push(Layer::new("p", "", "m", *angle, thickness));
    }
    CltLaminate::new(&laminate, &HashMap::from([("m".to_string(), material)])).unwrap()
}

/// One ply of 1 mm.
fn isotropic() -> CltLaminate {
    laminate(Material::new("m", "", E, E, NUE, E / 2.0 / (1.0 + NUE), RHO), false, 1.0, &[0.0])
}

fn carbon(symmetric: bool, thickness: f64, angles: &[f64]) -> CltLaminate {
    laminate(Material::new("m", "", 140000.0, 9000.0, 0.3, 4600.0, 1.6e-9), symmetric, thickness, angles)
}

fn buckling(a: f64, b: f64, load: [f64; 3], bc: [BoundaryCondition; 2], ansatz: Ansatz, terms: usize) -> BucklingInput {
    BucklingInput {
        length: a,
        width: b,
        n_x: load[0],
        n_y: load[1],
        n_xy: load[2],
        bc_x: bc[0],
        bc_y: bc[1],
        m: terms,
        n: terms,
        ansatz,
        ..Default::default()
    }
}

fn smallest(laminate: &CltLaminate, input: &BucklingInput) -> f64 {
    BucklingProblem::new(input).unwrap().critical_factor(laminate).unwrap().expect("buckles")
}

#[track_caller]
fn close(expected: f64, got: f64, tolerance: f64) {
    assert!((expected - got).abs() <= tolerance * expected.abs() + 1e-9, "expected {expected}, got {got}");
}

#[test]
fn buckling_of_an_isotropic_plate_is_exact() {
    for ratio in [0.7, 1.0, 2.0, 3.0] {
        let a = ratio * B;
        let expected = (1..=10)
            .map(|m| PI * PI * d_iso() / a / a * (f64::from(m * m) + ratio * ratio).powi(2) / f64::from(m * m))
            .fold(f64::INFINITY, f64::min);
        // The load is only a factor, however small.
        for load in [1.0, 1e-4] {
            let input = buckling(a, B, [-load, 0.0, 0.0], [SimplySimply; 2], Ansatz::Beam, 10);
            close(expected, -calculate_buckling(&isotropic(), &input).unwrap().n_crit.unwrap()[0], 1e-9);
        }
    }
}

#[test]
fn buckling_under_biaxial_compression_is_exact() {
    let laminate = carbon(true, 0.125, &[0.0, 90.0, 0.0]);
    let d = laminate.d_matrix();
    let (a, b) = (400.0, 250.0);
    let mut expected = f64::INFINITY;
    for m in 1..=8 {
        for n in 1..=8 {
            let (x, y) = ((f64::from(m) * PI / a).powi(2), (f64::from(n) * PI / b).powi(2));
            let energy = d[0][0] * x * x + 2.0 * (d[0][1] + 2.0 * d[2][2]) * x * y + d[1][1] * y * y;
            expected = expected.min(energy / (x + 0.5 * y));
        }
    }
    let load = [-1.0, -0.5, 0.0];
    close(expected, smallest(&laminate, &buckling(a, b, load, [SimplySimply; 2], Ansatz::Beam, 8)), 1e-9);
    close(expected, smallest(&laminate, &buckling(a, b, load, [SimplySimply; 2], Ansatz::Legendre, 14)), 1e-6);
}

/// Omega a^2 sqrt(rho t / D0) after Narita, EPI International Journal of
/// Engineering 8 (2025) table 1 and 2 (2019) tables 4 to 8.
#[test]
fn vibration_of_anisotropic_plates() {
    let quasi: &[f64] = &[0.0, 45.0, 90.0, -45.0];
    let angle: &[f64] = &[30.0, -30.0, 30.0, -30.0];
    let cases: [(&[f64], [BoundaryCondition; 2], &[f64]); 5] = [
        (quasi, [SimplySimply; 2], &[46.068, 97.533, 139.94, 174.31, 198.99]),
        (quasi, [ClampedClamped; 2], &[90.050, 151.32, 212.95, 245.61, 274.35]),
        (quasi, [ClampedFree, FreeFree], &[11.087, 19.223, 51.432, 69.780, 83.314]),
        (angle, [FreeFree; 2], &[0.0, 0.0, 0.0, 24.00, 35.95, 65.37, 72.90, 78.09]),
        (angle, [SimplySimply; 2], &[51.80, 101.1, 144.1, 172.7, 208.1]),
    ];
    let a: f64 = 500.0;
    let et = 10000.0;
    let d0 = et / 12.0 / (1.0 - 0.09 * et / 150000.0);
    for (angles, bc, expected) in cases {
        let laminate = laminate(Material::new("m", "", 150000.0, et, 0.3, 5000.0, 1.6e-9), true, 0.125, angles);
        let input = VibrationInput { length: a, width: a, bc_x: bc[0], bc_y: bc[1], m: 14, n: 14, ..Default::default() };
        let modes = calculate_vibration(&laminate, &input).unwrap().modes;
        for (mode, expected) in modes.iter().zip(expected) {
            close(*expected, mode.eigenvalue.sqrt() * a * a * (1.6e-9 / d0).sqrt(), 2e-3);
        }
    }
}

/// Leissa's values for the square isotropic plate, with the old family.
#[test]
fn vibration_of_isotropic_plates() {
    let a: f64 = 500.0;
    for (bc, tolerance, expected) in [
        ([SimplySimply; 2], 1e-4, [19.7392, 49.3480, 49.3480, 78.9568]),
        ([ClampedClamped; 2], 2e-3, [35.992, 73.413, 73.413, 108.27]),
        ([ClampedClamped, SimplySimply], 2e-3, [28.951, 54.743, 69.327, 94.585]),
        ([ClampedFree, FreeFree], 1e-2, [3.4917, 8.5246, 21.429, 27.331]),
    ] {
        let input = VibrationInput { bc_x: bc[0], bc_y: bc[1], m: 10, n: 10, ansatz: Ansatz::Beam, ..Default::default() };
        let modes = calculate_vibration(&isotropic(), &input).unwrap().modes;
        for (mode, expected) in modes.iter().zip(expected) {
            close(expected, mode.eigenvalue.sqrt() * a * a * (RHO / d_iso()).sqrt(), tolerance);
        }
    }
}

/// Navier's series for a pressure and for an off-centre point force.
#[test]
fn deflection_of_a_simply_supported_plate() {
    let (x0, y0, p, f) = (0.3 * B, 0.4 * B, 0.01, 5.0);
    let mut expected = [0.0; 2];
    for m in 1..400u32 {
        for n in 1..400u32 {
            let (fm, fn_) = (f64::from(m), f64::from(n));
            let stiffness = d_iso() * PI.powi(4) * ((fm * fm + fn_ * fn_) / B / B).powi(2);
            let shape = (fm * PI * x0 / B).sin() * (fn_ * PI * y0 / B).sin();
            if m % 2 == 1 && n % 2 == 1 {
                expected[0] += 16.0 * p / PI / PI / fm / fn_ / stiffness * shape;
            }
            expected[1] += 4.0 * f / B / B * shape * shape / stiffness;
        }
    }
    let loads = [NamedLoad::surface("p", p), NamedLoad::point("F", x0 - B / 2.0, y0 - B / 2.0, f)];
    // Under the force the moment is infinite, so the series converges slower.
    for ((load, expected), tolerance) in loads.into_iter().zip(expected).zip([1e-5, 1.5e-3]) {
        let input = DeformationInput { length: B, width: B, m: 20, n: 20, loads: vec![load], ..Default::default() };
        let result = calculate_deformation(&isotropic(), &input).unwrap();
        // The sampled surface has 41 points; 0.3 and 0.4 of the span are two of them.
        close(expected, result.surface[16][12], tolerance);
    }
}

/// All pairs of edges: for an orthotropic laminate both families agree, with
/// D16 and D26 the beam modes come from above.
#[test]
fn all_edges_agree_with_the_beam_modes() {
    for (angles, lower) in [(&[0.0, 90.0][..], 0.999), (&[45.0, -45.0, 0.0, 90.0], 0.97)] {
        let laminate = carbon(true, 0.25, angles);
        for bcx in BoundaryCondition::ALL {
            for bcy in BoundaryCondition::ALL {
                let input = |ansatz, terms| buckling(500.0, 400.0, [-1.0, -0.2, 0.3], [bcx, bcy], ansatz, terms);
                let polynomials = input(Ansatz::Legendre, 12);
                if polynomials.geometry().is_movable() {
                    assert_eq!(
                        calculate_buckling(&laminate, &polynomials).unwrap_err(),
                        BucklingError::Plate(PlateError::Movable)
                    );
                    continue;
                }
                let legendre = smallest(&laminate, &polynomials);
                let beam = smallest(&laminate, &input(Ansatz::Beam, 20));
                assert!(legendre <= beam * 1.0001 && legendre >= beam * lower, "{bcx:?} {bcy:?}: {legendre} {beam}");
            }
        }
    }
}

/// Splitting by point symmetry changes nothing: a stiffener without stiffness
/// takes the symmetry away.
#[test]
fn the_blocks_do_not_change_the_frequencies() {
    let laminate = carbon(true, 0.25, &[45.0, -45.0, 0.0, 90.0]);
    for bc in [[ClampedClamped; 2], [ClampedClamped, FreeFree], [FreeFree; 2]] {
        let mut input = VibrationInput { width: 400.0, bc_x: bc[0], bc_y: bc[1], m: 14, n: 14, ..Default::default() };
        let symmetric = calculate_vibration(&laminate, &input).unwrap();
        input.stiffeners.push(stiffener(StiffenerDirection::X, 50.0, 0.0, 0.0, 1.0));
        let general = calculate_vibration(&laminate, &input).unwrap();
        for (a, b) in symmetric.modes.iter().zip(&general.modes).take(10) {
            close(a.frequency, b.frequency, 1e-3);
        }
    }
}

fn stiffener(direction: StiffenerDirection, position: f64, ei: f64, gj: f64, area: f64) -> Stiffener {
    Stiffener {
        name: "s".into(),
        direction,
        position,
        geometry: StiffenerGeometry::Direct { e: E, i: ei / E, g: 1000.0, j: gj / 1000.0, a: area, rho: 0.0 },
    }
}

/// sigma b^2 t / (pi^2 D) of a simply supported plate, gamma = E I / (b D),
/// delta = A / (b t).
fn stiffened(ratio: f64, direction: StiffenerDirection, positions: &[f64], gamma: f64, delta: f64) -> f64 {
    let mut input =
        buckling(ratio * B, B, [-PI * PI * d_iso() / B / B, 0.0, 0.0], [SimplySimply; 2], Ansatz::Legendre, 12);
    input.stiffeners_carry_load = true;
    let size = if direction == StiffenerDirection::X { B } else { ratio * B };
    for position in positions {
        input.stiffeners.push(stiffener(direction, (position - 0.5) * size, gamma * B * d_iso(), 0.0, delta * B));
    }
    smallest(&isotropic(), &input)
}

/// Stiffeners that buckle with the plate, after R. Barbre, NACA TM 904 (1939),
/// tables 2 and 5.
#[test]
fn bending_stiffeners_follow_the_plate() {
    use StiffenerDirection::{X, Y};
    let third = 1.0 / 3.0;
    for (direction, position, ratio, gamma, expected) in [
        (X, third, 0.6, 5.0, 9.849),
        (X, third, 1.0, 5.0, 8.959),
        (X, third, 1.8, 10.0, 9.754),
        (X, 0.25, 1.4, 5.0, 6.643),
        (X, 0.25, 1.0, 10.0, 8.266),
        (Y, third, 0.4, 5.0, 11.265),
        (Y, third, 1.0, 5.0, 5.694),
        (Y, third, 1.8, 15.0, 4.329),
        (Y, 0.25, 0.4, 10.0, 11.907),
        (Y, 0.25, 1.8, 10.0, 4.472),
    ] {
        close(expected, stiffened(ratio, direction, &[position], gamma, 0.0), 1e-3);
    }
}

/// A central stiffener buckles with the plate up to a limit; from there on the
/// antisymmetric mode with k = 16 governs, however stiff it gets.
#[test]
fn the_mode_changes_at_the_minimum_stiffness() {
    let k = |gamma| stiffened(1.0, StiffenerDirection::X, &[0.5], gamma, 0.0);
    close(4.0, k(0.0), 1e-5);
    assert!(k(1.0) < k(3.0) && k(3.0) < k(6.0) && k(6.0) < 16.0);
    for gamma in [8.0, 30.0, 1e4, 1e8] {
        close(16.0, k(gamma), 1e-5);
    }
}

/// A stiffener that carries its share of the load buckles earlier. The values
/// are eLamX's, from the exact solution w = f(y) sin(m pi x / a) with the jump
/// of the shear force at the stiffener.
#[test]
fn a_loaded_stiffener_lowers_the_load() {
    for (position, gamma, delta, expected) in [
        (0.5, 0.0, 0.1, 3.32866),
        (0.5, 5.0, 0.0, 12.79601),
        (0.5, 5.0, 0.1, 11.05067),
        (0.5, 10.0, 0.2, 15.5441),
        (1.0 / 3.0, 5.0, 0.1, 8.4133),
        (1.0 / 3.0, 50.0, 0.2, 10.85209),
    ] {
        close(expected, stiffened(1.0, StiffenerDirection::X, &[position], gamma, delta), 1e-3);
    }
}

/// Stiff in bending and torsion: each half buckles for itself like a plate
/// clamped at the stiffener, with D16 and D26 as well.
#[test]
fn a_rigid_stiffener_clamps_both_halves() {
    let laminate = carbon(true, 0.25, &[45.0, -45.0, 0.0, 90.0]);
    let d22 = laminate.d_matrix()[1][1];
    let load = [-1.0, 0.0, 0.0];
    let half = buckling(300.0, 100.0, load, [SimplySimply, SimplyClamped], Ansatz::Legendre, 20);
    let expected = smallest(&laminate, &half);
    for factor in [1e5, 1e8] {
        let mut input = buckling(300.0, 200.0, load, [SimplySimply; 2], Ansatz::Legendre, 20);
        let stiffness = factor * 200.0 * d22;
        input.stiffeners.push(stiffener(StiffenerDirection::X, 0.0, stiffness, stiffness, 0.0));
        close(expected, smallest(&laminate, &input), 3e-3);
    }
}

/// Twice the terms: the same as solving that size in full, and no change for
/// an exact solution. For beam modes the polynomials, where they are lower.
#[test]
fn accuracy_is_the_distance_to_better_functions() {
    let angle = carbon(false, 2.0, &[45.0]);
    for load in [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, -0.5, 0.3]] {
        for bc in [SimplySimply, ClampedClamped, ClampedFree] {
            for ansatz in [Ansatz::Beam, Ansatz::Legendre] {
                let mut input = buckling(500.0, 400.0, load, [bc, SimplySimply], ansatz, 4);
                input.n = 5;
                let coarse = calculate_buckling(&angle, &input).unwrap().critical_factor;
                let accuracy = buckling_accuracy(&angle, &input, coarse).unwrap();
                (input.m, input.n) = (8, 10);
                let mut fine = smallest(&angle, &input);
                let mut expected = (ansatz, 8, 10);
                if ansatz == Ansatz::Beam {
                    let legendre = smallest(&angle, &BucklingInput { ansatz: Ansatz::Legendre, m: 20, n: 20, ..input });
                    if legendre < fine {
                        (fine, expected) = (legendre, (Ansatz::Legendre, 20, 20));
                    }
                }
                assert_eq!((accuracy.ansatz, accuracy.m, accuracy.n), expected);
                close(fine, accuracy.refined_factor, 1e-7);
                let change = accuracy.change.unwrap();
                assert!((change - (1.0 - fine / coarse.unwrap())).abs() < 1e-7);
                assert_eq!(accuracy.inaccurate, change > 0.05);
            }
        }
    }
    let exact = buckling(B, B, [-1.0, 0.0, 0.0], [SimplySimply; 2], Ansatz::Beam, 20);
    let accuracy = buckling_accuracy(&isotropic(), &exact, Some(smallest(&isotropic(), &exact))).unwrap();
    assert!(accuracy.change.unwrap() < 1e-7 && !accuracy.inaccurate);
}

/// The case of eLamX's report: 13 % too high, of which twice the beam modes
/// show 4 %. And a plate whose first terms do not buckle at all.
#[test]
fn a_useless_buckling_load_is_marked() {
    let laminate = checked(false, 1.0, &[45.0]);
    let input = buckling(500.0, 500.0, [-1.0, 0.0, 0.0], [SimplySimply; 2], Ansatz::Beam, 10);
    let accuracy = buckling_accuracy(&laminate, &input, Some(smallest(&laminate, &input))).unwrap();
    assert!(accuracy.inaccurate && accuracy.ansatz == Ansatz::Legendre);
    assert!((accuracy.change.unwrap() - 0.112).abs() < 5e-4, "{:?}", accuracy.change);

    let shear = buckling(500.0, 500.0, [0.0, 0.0, 1.0], [SimplySimply; 2], Ansatz::Legendre, 1);
    assert_eq!(BucklingProblem::new(&shear).unwrap().critical_factor(&laminate).unwrap(), None);
    let accuracy = buckling_accuracy(&laminate, &shear, None).unwrap();
    assert!(accuracy.inaccurate && accuracy.change.is_none() && accuracy.refined_factor > 0.0);

    // Polynomials refuse this plate, so only twice the terms count.
    let movable = buckling(500.0, 500.0, [-1.0, 0.0, 0.0], [SimplyFree, FreeFree], Ansatz::Beam, 6);
    let factor = BucklingProblem::new(&movable).unwrap().critical_factor(&laminate).unwrap();
    assert!(buckling_accuracy(&laminate, &movable, factor).is_none_or(|a| a.ansatz == Ansatz::Beam));
}

/// f sqrt(rho) does not depend on the density. With real ones the old solver
/// stopped too early.
#[test]
fn vibration_does_not_depend_on_the_unit_of_mass() {
    for (bc, expected) in
        [([ClampedFree; 2], [51.6, 151.8, 193.6]), ([SimplySimply, FreeFree], [61.5, 126.2, 255.7])]
    {
        for factor in [1.0, 1e6] {
            let material = Material::new("m", "", 140000.0, 9000.0, 0.3, 4600.0, 1.6e-9 * factor);
            let laminate = laminate(material, true, 0.125, &[45.0, -45.0, 0.0, 90.0]);
            let input = VibrationInput {
                length: 200.0,
                width: 200.0,
                bc_x: bc[0],
                bc_y: bc[1],
                m: 10,
                n: 10,
                ansatz: Ansatz::Beam,
                ..Default::default()
            };
            let modes = calculate_vibration(&laminate, &input).unwrap().modes;
            for (mode, expected) in modes.iter().zip(expected) {
                assert!((mode.frequency * factor.sqrt() - expected).abs() < 0.06, "{} {expected}", mode.frequency);
            }
        }
    }
}

/// The short way to the critical load, only the smallest factor with its shape,
/// against the full solution: every edge condition, both families of shear, loads of mixed sign, and double and almost double modes.
#[test]
fn the_critical_mode_alone_is_that_of_the_full_solution() {
    let mut state = 11u64;
    let mut random = |n: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as usize % n
    };
    let conditions = [SimplySimply, ClampedClamped, SimplyClamped, ClampedFree, SimplyFree, FreeFree];
    // sqrt(2) and sqrt(6): one and two half waves, two and three buckle alike.
    let ratios = [2.0f64.sqrt(), 2.0f64.sqrt() * (1.0 + 1e-10), 6.0f64.sqrt() * (1.0 - 1e-6), 1.0, 0.4, 3.1];
    let loads =
        [[-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.7, -0.4], [1.0, -0.2, 0.0], [1.0, 0.5, 0.0], [-1.0, -1.0, 2.0]];
    let (mut buckled, mut safe) = (0, 0);
    for run in 0..400 {
        let ansatz = if run % 2 == 0 { Ansatz::Beam } else { Ansatz::Legendre };
        let size = [1e-6, 1.0, 1e6][random(3)];
        let load = loads[random(6)].map(|n| n * size);
        let bc = [conditions[random(6)], conditions[random(4)]];
        let input = buckling(B * ratios[random(6)], B, load, bc, ansatz, 4 + random(5));
        let Ok(problem) = BucklingProblem::new(&input) else { continue };
        let laminate = if random(3) == 0 { isotropic() } else { carbon(true, 0.125, &[[0.0, 45.0, 30.0][random(3)], -45.0, 90.0]) };
        let full = calculate_buckling(&laminate, &input).unwrap();
        let Some(mode) = problem.critical_mode(&laminate).unwrap() else {
            safe += 1;
            assert!(full.critical_factor.is_none_or(|f| f * size > 1e9), "{run}: {:?}", full.critical_factor);
            continue;
        };
        buckled += 1;
        let factor = full.critical_factor.unwrap();
        close(factor, mode.factor, 1e-9);
        // The shape satisfies (K + factor Kg) a = 0. Which of two equal modes
        // it is does not matter.
        let matrices = problem.matrices(&laminate);
        let a = mode.shape.concat();
        let largest = (0..a.len()).map(|i| matrices.stiffness[(i, i)]).fold(0.0, f64::max);
        for i in 0..a.len() {
            let rest: f64 = (0..a.len())
                .map(|j| (matrices.stiffness[(i, j)] + mode.factor * matrices.geometric_stiffness[(i, j)]) * a[j])
                .sum();
            assert!(rest.abs() < 1e-7 * largest, "{run}: {rest} of {largest}");
        }
        assert!(problem.withstands(&laminate, factor * (1.0 - 1e-6)).unwrap());
        assert!(!problem.withstands(&laminate, factor * (1.0 + 1e-6)).unwrap());
        let d = input.d_matrix.matrix(&laminate);
        assert_eq!(problem.critical_mode_for(&d).unwrap().unwrap(), mode);
    }
    assert!(buckled > 200 && safe > 5, "{buckled} {safe}");
}

/// Up to eLamX 3.0 the eigenvalue iteration stopped at an absolute limit, and a
/// load of 0.001 N/mm gave a critical load up to 5 % too high.
#[test]
fn units_and_the_size_of_the_load_do_not_matter() {
    let angles = [30.0, -45.0, 90.0, 0.0];
    let input = buckling(400.0, 200.0, [-1.0, 0.0, 0.3], [ClampedClamped; 2], Ansatz::Beam, 6);
    let expected = calculate_buckling(&carbon(true, 0.125, &angles), &input).unwrap().critical_factor.unwrap();
    for load in [1e-9, 1e-3, 1e3, 1e9] {
        let scaled = BucklingInput { n_x: -load, n_xy: 0.3 * load, ..input.clone() };
        close(expected, load * calculate_buckling(&carbon(true, 0.125, &angles), &scaled).unwrap().critical_factor.unwrap(), 1e-10);
    }
    // In m and Pa: N/m is 1000 times N/mm.
    let material = Material::new("m", "", 140000.0e6, 9000.0e6, 0.3, 4600.0e6, 1600.0);
    let metres = BucklingInput { length: 0.4, width: 0.2, ..input };
    let factor = calculate_buckling(&laminate(material, true, 0.125e-3, &angles), &metres).unwrap().critical_factor.unwrap();
    close(1000.0 * expected, factor, 1e-10);
}

/// Findings of the Java robustness tests of December 2026.
#[test]
fn a_plate_under_tension_does_not_buckle_through_rounding_errors() {
    let laminate = carbon(true, 0.825, &[6.43, -9.49, 45.0, 135.0, 45.0, 29.1]);
    for ansatz in [Ansatz::Beam, Ansatz::Legendre] {
        let input = BucklingInput { m: 6, n: 5, ..buckling(6537.2, 17586.2, [0.0, 0.506, 0.0], [SimplyClamped, FreeFree], ansatz, 6) };
        assert_eq!(calculate_buckling(&laminate, &input).unwrap().critical_factor, None);
        assert_eq!(BucklingProblem::new(&input).unwrap().critical_factor(&laminate).unwrap(), None);
    }
}

/// What holds for every plate, whatever its layup: exchanging the axes and
/// reflecting the plate change nothing, more terms never raise a load,
/// deflections add up, and two forces may change places (Maxwell and Betti).
#[test]
fn symmetries_and_bounds_hold_for_random_plates() {
    let mut state = 77u64;
    let mut random = |n: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as usize % n
    };
    let conditions = [SimplySimply, ClampedClamped, FreeFree, SimplyClamped, ClampedFree, SimplyFree];
    // Beside a stiffener, deflections are small against those of the plate.
    let near = |expected: f64, got: f64, size: f64, what: &str| {
        assert!((expected - got).abs() <= 1e-7 * size, "{what}: {expected} {got}");
    };
    let (mut loads_compared, mut deflections_compared) = (0, 0);
    for run in 0..150 {
        let ansatz = if run % 2 == 0 { Ansatz::Beam } else { Ansatz::Legendre };
        let angles: Vec<f64> = (0..1 + random(5)).map(|_| random(180) as f64 - 90.0).collect();
        let (a, b) = (50.0 + random(1000) as f64, 50.0 + random(1000) as f64);
        // The second pair is symmetric, so that the reflection leaves it alone.
        let bc = [conditions[random(6)], conditions[random(3)]];
        let load = [-1.0, random(3) as f64 - 1.0, random(5) as f64 / 2.0 - 1.0];
        let thickness = 0.05 + random(20) as f64 / 10.0;
        let position = (random(17) as f64 - 8.0) / 20.0;
        let made = |change: &dyn Fn(f64) -> f64| {
            carbon(true, thickness, &angles.iter().map(|angle| change(*angle)).collect::<Vec<_>>())
        };
        let (original, exchanged, reflected) = (made(&|x| x), made(&|x| 90.0 - x), made(&|x| -x));
        let ei = d_iso() * thickness.powi(3) * 300.0;
        let beam = |direction, position| vec![stiffener(direction, position, ei, ei / 5.0, 20.0)];
        let stiffened = random(2) == 0;

        let mut input = buckling(a, b, load, bc, ansatz, 5);
        input.n = 6;
        let mut swapped = buckling(b, a, [load[1], load[0], load[2]], [bc[1], bc[0]], ansatz, 6);
        swapped.n = 5;
        let mut mirrored = BucklingInput { n_xy: -load[2], ..input.clone() };
        if stiffened {
            input.stiffeners = beam(StiffenerDirection::X, position * b);
            swapped.stiffeners = beam(StiffenerDirection::Y, position * b);
            mirrored.stiffeners = beam(StiffenerDirection::X, -position * b);
            for plate in [&mut input, &mut swapped, &mut mirrored] {
                plate.stiffeners_carry_load = run % 3 == 0;
            }
        }
        let factor = |laminate: &CltLaminate, input: &BucklingInput| {
            BucklingProblem::new(input).and_then(|p| p.critical_factor(laminate)).ok().flatten()
        };
        if let Some(expected) = factor(&original, &input) {
            loads_compared += 1;
            close(expected, factor(&exchanged, &swapped).unwrap(), 1e-7);
            // Not for the beam modes of a free plate, one of which is neither
            // even nor odd. Below 1 % here.
            let symmetric = ansatz == Ansatz::Legendre || bc[1] != FreeFree;
            let tolerance = if symmetric { 1e-7 } else { 1e-2 };
            close(expected, factor(&reflected, &mirrored).unwrap(), tolerance);
            let finer = factor(&original, &BucklingInput { m: 7, n: 8, ..input.clone() }).unwrap();
            assert!(finer <= expected * (1.0 + 1e-9), "{run}: {finer} above {expected}");
        }

        // Two of the 41 x 41 points of the sampled surface, off the edges.
        let (p, q) = ([5 + random(30), 5 + random(30)], [5 + random(30), 5 + random(30)]);
        let force = |at: [usize; 2], f: f64| {
            NamedLoad::point("F", (at[0] as f64 / 40.0 - 0.5) * a, (at[1] as f64 / 40.0 - 0.5) * b, f)
        };
        let bending = |loads: Vec<NamedLoad>| {
            let input = DeformationInput {
                length: a,
                width: b,
                bc_x: bc[0],
                bc_y: bc[1],
                m: 5,
                n: 6,
                // A force gets functions of its own, so the two calculations
                // only share a space with beam modes.
                ansatz: Ansatz::Beam,
                loads,
                stiffeners: input.stiffeners.clone(),
                ..Default::default()
            };
            calculate_deformation(&original, &input).ok().map(|r| r.surface)
        };
        let (Some(first), Some(second)) = (bending(vec![force(p, 1.0)]), bending(vec![force(q, 1.0)])) else { continue };
        deflections_compared += 1;
        let size = first.iter().chain(&second).flatten().fold(0.0f64, |m, w| m.max(w.abs()));
        near(first[q[1]][q[0]], second[p[1]][p[0]], size, "Betti");
        let both = bending(vec![force(p, 2.0), force(q, -3.0)]).unwrap();
        for (y, x) in [(20, 20), (7, 31), (p[1], p[0])] {
            near(2.0 * first[y][x] - 3.0 * second[y][x], both[y][x], 5.0 * size, "sum");
        }
    }
    assert!(loads_compared > 60 && deflections_compared > 60, "{loads_compared} {deflections_compared}");
}

/// The material of the check values that came with eLamX's nested functions.
fn checked(symmetric: bool, thickness: f64, angles: &[f64]) -> CltLaminate {
    laminate(Material::new("m", "", 141000.0, 9340.0, 0.35, 4500.0, 1.6e-9), symmetric, thickness, angles)
}

/// The smallest load factor, the fundamental frequency and the work of a force
/// for 10, 11, 12 and 20 terms, from eLamX 3.3.
#[test]
fn legendre_results_are_those_of_elamx() {
    let compression = [-1.0, 0.0, 0.0];
    let plate = |a, b, load, bc| buckling(a, b, load, bc, Ansatz::Legendre, 10);
    let carrying = |positions: [f64; 2]| {
        let mut input = plate(500.0, 300.0, compression, [ClampedClamped, SimplySimply]);
        input.stiffeners = positions.map(|y| stiffener(StiffenerDirection::X, y, 2e6, 1e5, 20.0)).to_vec();
        input.stiffeners_carry_load = true;
        input
    };
    for (laminate, input, expected) in [
        (
            checked(false, 1.0, &[45.0]),
            plate(500.0, 500.0, compression, [SimplySimply; 2]),
            [0.5257299, 0.5244509, 0.5234172, 0.5177695],
        ),
        (
            checked(true, 0.125, &[0.0, 45.0, -45.0, 90.0]),
            plate(600.0, 200.0, [-1.0, 0.0, 0.5], [SimplySimply, ClampedFree]),
            [1.060474, 1.060469, 1.060463, 1.060452],
        ),
        (checked(false, 0.25, &[0.0, 90.0, 0.0]), carrying([-60.0, 90.0]), [2.453596, 2.445234, 2.444443, 2.429008]),
        (checked(false, 0.25, &[0.0, 90.0, 0.0]), carrying([-75.0, 75.0]), [2.453463, 2.432180, 2.431822, 2.431746]),
    ] {
        for (terms, value) in [10, 11, 12, 20].into_iter().zip(expected) {
            close(value, smallest(&laminate, &BucklingInput { m: terms, n: terms, ..input.clone() }), 6e-7);
        }
    }

    let square = checked(true, 0.25, &[45.0, -45.0]);
    let angle_ply = checked(true, 0.25, &[30.0, -30.0]);
    for (terms, work, frequency) in
        [(10, 45.65801, 2.649583), (11, 45.72495, 2.648550), (12, 45.78426, f64::NAN), (20, 45.92001, 2.645395)]
    {
        let input = DeformationInput {
            m: terms,
            n: terms,
            loads: vec![NamedLoad::point("F", 100.0, -50.0, 10.0)],
            ..Default::default()
        };
        // One of the 41 x 41 points of the surface.
        close(work, 10.0 * calculate_deformation(&square, &input).unwrap().surface[16][28], 2e-7);
        let input = VibrationInput { length: 600.0, width: 300.0, bc_x: ClampedFree, bc_y: FreeFree, m: terms, n: terms, ..Default::default() };
        let first = calculate_vibration(&angle_ply, &input).unwrap().fundamental_frequency;
        assert!((first - frequency).abs() < 1e-6 || frequency.is_nan(), "{terms}: {first}");
    }
}

/// A plate with up to three stiffeners each way, some of them mirrored.
struct RandomPlate {
    laminate: Vec<f64>,
    symmetric: bool,
    size: [f64; 2],
    bc: [BoundaryCondition; 2],
    load: [f64; 3],
    stiffeners: Vec<(StiffenerDirection, f64, f64)>,
    carry: bool,
    forces: Vec<[f64; 3]>,
}

impl RandomPlate {
    fn new(random: &mut impl FnMut(usize) -> usize) -> Self {
        let conditions = [SimplySimply, ClampedClamped, SimplyClamped, ClampedFree, SimplyFree, FreeFree];
        let size = [100.0 + random(900) as f64, 100.0 + random(900) as f64];
        let mut stiffeners = Vec::new();
        for (direction, across) in [(StiffenerDirection::X, size[1]), (StiffenerDirection::Y, size[0])] {
            for _ in 0..random(3) {
                let position = across * (random(960) as f64 / 1000.0 - 0.48);
                stiffeners.push((direction, position, 10f64.powi(random(5) as i32 + 3)));
                if random(2) == 0 {
                    stiffeners.push((direction, -position, 10f64.powi(random(5) as i32 + 3)));
                }
            }
        }
        RandomPlate {
            laminate: (0..1 + random(4)).map(|_| 5.0 * random(36) as f64 - 85.0).collect(),
            symmetric: random(2) == 0,
            size,
            bc: [conditions[random(6)], conditions[random(4)]],
            load: [-1.0, random(11) as f64 / 10.0 - 0.5, random(21) as f64 / 10.0 - 1.0],
            stiffeners,
            carry: random(2) == 0,
            forces: (0..random(4))
                .map(|_| [size[0] * (random(100) as f64 / 100.0 - 0.5), size[1] * (random(100) as f64 / 100.0 - 0.5), 1.0 + random(9) as f64])
                .collect(),
        }
    }

    /// Reflected at the middle of y, whose edges have to be alike.
    fn mirrored(&self) -> Self {
        RandomPlate {
            laminate: self.laminate.iter().map(|angle| -angle).collect(),
            load: [self.load[0], self.load[1], -self.load[2]],
            stiffeners: self
                .stiffeners
                .iter()
                .map(|&(d, at, ei)| (d, if d == StiffenerDirection::X { -at } else { at }, ei))
                .collect(),
            forces: self.forces.iter().map(|&[x, y, f]| [x, -y, f]).collect(),
            ..*self
        }
    }

    /// Load factor, the first ten frequencies and the work of the forces, as
    /// far as the plate has them.
    fn results(&self, terms: usize) -> (Option<f64>, Vec<f64>, Option<f64>) {
        let laminate = checked(self.symmetric, 0.25, &self.laminate);
        let stiffeners: Vec<Stiffener> =
            self.stiffeners.iter().map(|&(direction, at, ei)| stiffener(direction, at, ei, ei / 20.0, 20.0)).collect();
        let mut input = buckling(self.size[0], self.size[1], self.load, self.bc, Ansatz::Legendre, terms);
        input.stiffeners = stiffeners.clone();
        input.stiffeners_carry_load = self.carry;
        let factor = BucklingProblem::new(&input).unwrap().critical_factor(&laminate).unwrap();
        let input = VibrationInput {
            length: self.size[0],
            width: self.size[1],
            bc_x: self.bc[0],
            bc_y: self.bc[1],
            m: terms,
            n: terms,
            stiffeners: stiffeners.clone(),
            ..Default::default()
        };
        let modes = calculate_vibration(&laminate, &input).unwrap().modes;
        let mut loads: Vec<NamedLoad> = self.forces.iter().map(|f| NamedLoad::point("F", f[0], f[1], f[2])).collect();
        loads.push(NamedLoad::surface("p", 0.001));
        let input = DeformationInput {
            length: self.size[0],
            width: self.size[1],
            bc_x: self.bc[0],
            bc_y: self.bc[1],
            m: terms,
            n: terms,
            loads,
            stiffeners,
            ..Default::default()
        };
        let work = DeformationProblem::new(&input).ok().map(|problem| {
            let shape = problem.calculate(&laminate).unwrap().coefficients.concat();
            problem.load().iter().zip(shape).map(|(f, a)| f * a).sum()
        });
        (factor, modes.iter().take(10).map(|mode| mode.frequency).collect(), work)
    }
}

fn generator(seed: u64) -> impl FnMut(usize) -> usize {
    let mut state = seed;
    move |n| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as usize % n
    }
}

/// The functions with one term more contain those before, whatever stiffeners
/// and forces there are. So no load factor and no frequency can rise, and the
/// work of the forces cannot fall.
#[test]
fn more_legendre_terms_never_give_a_worse_result() {
    let mut random = generator(11);
    for run in 0..10 {
        let plate = RandomPlate::new(&mut random);
        let (mut factor, mut frequencies, mut work): (Option<f64>, Vec<f64>, Option<f64>) = (None, Vec::new(), None);
        for terms in 4..=16 {
            let (f, modes, w) = plate.results(terms);
            assert!(factor.is_none() || f.unwrap() <= factor.unwrap() * (1.0 + 1e-7), "{run}, {terms}: {f:?} above {factor:?}");
            for (i, (before, now)) in frequencies.iter().zip(&modes).enumerate() {
                let near_zero = 1e-3 * frequencies.last().unwrap();
                assert!(*now <= before * (1.0 + 1e-6) + near_zero * 1e-2, "{run}, {terms}, mode {i}: {now} above {before}");
            }
            assert!(work.is_none_or(|before| w.unwrap() >= before * (1.0 - 1e-7)), "{run}, {terms}: {w:?} below {work:?}");
            (factor, frequencies, work) = (f, modes, w);
        }
    }
}

/// A plate and its mirror image have the same results.
#[test]
fn legendre_results_do_not_depend_on_the_side_a_plate_is_seen_from() {
    let mut random = generator(12);
    for run in 0..40 {
        let mut plate = RandomPlate::new(&mut random);
        plate.bc[1] = [SimplySimply, ClampedClamped][random(2)];
        let terms = 6 + random(9);
        let (one, other) = (plate.results(terms), plate.mirrored().results(terms));
        assert_eq!(one.0.is_some(), other.0.is_some());
        if let (Some(a), Some(b)) = (one.0, other.0) {
            close(a, b, 1e-6);
        }
        for (a, b) in one.1.iter().zip(&other.1) {
            assert!((a - b).abs() <= 1e-7 * one.1[9], "{run}: {a} {b}");
        }
        if let (Some(a), Some(b)) = (one.2, other.2) {
            close(a, b, 1e-6);
        }
    }
}

/// Before, 1656.9 with 10 and 2412.4 with 11 terms, for a true value of 1541.
#[test]
fn eleven_terms_are_not_worse_than_ten() {
    let laminate = checked(true, 0.006078492748105021, &[90.0, -39.47914296294429, 90.0, -1.1218549931035824]);
    let load = [0.877990595197395, 0.0, -0.6067883506277384];
    let mut input = buckling(0.49381058836780817, 1.4152056059516744, load, [SimplyClamped; 2], Ansatz::Legendre, 10);
    input.d_matrix = DMatrixKind::SpecialOrthotropic;
    let mut before = smallest(&laminate, &input);
    for terms in 11..=24 {
        (input.m, input.n) = (terms, terms);
        let value = smallest(&laminate, &input);
        assert!(value <= before * (1.0 + 1e-8), "{terms}: {value} above {before}");
        before = value;
    }
    close(1541.0, before, 0.01);
}

/// Their functions are almost the same; the matrix has to stay regular.
#[test]
fn stiffeners_close_together_do_not_spoil_the_equations() {
    let laminate = checked(true, 0.25, &[0.0, 45.0, -45.0, 90.0]);
    let mut before = f64::INFINITY;
    for terms in [16, 20, 24, 30] {
        let mut input = buckling(834.0, 109.0, [0.0, -1.0, 0.0], [SimplySimply, FreeFree], Ansatz::Legendre, terms);
        input.stiffeners = vec![
            stiffener(StiffenerDirection::X, -27.3, 1.17e8, 1.56e7, 0.0),
            stiffener(StiffenerDirection::X, -26.0, 1.17e8, 1.56e7, 0.0),
            stiffener(StiffenerDirection::Y, 208.5, 8.96e8, 1.19e8, 0.0),
        ];
        let value = smallest(&laminate, &input);
        assert!(value <= before * (1.0 + 1e-7), "{terms}: {value} above {before}");
        before = value;
    }
}

/// Every number may come from a file.
#[test]
fn inadmissible_plates_are_reported() {
    let plate = isotropic();
    let good = buckling(500.0, 300.0, [-1.0, 0.0, 0.0], [SimplySimply; 2], Ansatz::Legendre, 4);
    for bad in [
        BucklingInput { length: 0.0, ..good.clone() },
        BucklingInput { width: -500.0, ..good.clone() },
        BucklingInput { length: f64::NAN, ..good.clone() },
        BucklingInput { width: f64::INFINITY, ..good.clone() },
        BucklingInput { m: 0, ..good.clone() },
        BucklingInput { n: 0, ..good.clone() },
        BucklingInput { n_x: f64::NAN, ..good.clone() },
        BucklingInput { n_xy: f64::INFINITY, ..good.clone() },
    ] {
        assert!(calculate_buckling(&plate, &bad).is_err(), "{bad:?}");
    }
    let bent = |length: f64, force: f64| {
        let input = DeformationInput {
            length,
            width: 300.0,
            m: 4,
            n: 4,
            loads: vec![NamedLoad::point("F", 0.0, 0.0, force)],
            ..Default::default()
        };
        calculate_deformation(&plate, &input)
    };
    assert!(bent(500.0, 1.0).is_ok());
    for (length, force) in [(0.0, 1.0), (f64::NAN, 1.0), (500.0, f64::NAN), (500.0, f64::INFINITY), (500.0, 1e308)] {
        assert!(bent(length, force).is_err(), "{length} {force}");
    }
    let vibration = VibrationInput { length: 0.0, width: 300.0, m: 4, n: 4, ..Default::default() };
    assert!(calculate_vibration(&plate, &vibration).is_err());
}
