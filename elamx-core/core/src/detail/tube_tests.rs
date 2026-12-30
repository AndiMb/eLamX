//! Textbook values and a second way of calculation for the buckling of tubes.
//! The comparison with eLamX is in `tests/java_strength.rs`.

use super::tube::{self, TubeLoad, TubeResult};
use super::tube_buckling::{Load, TubeBuckling};
use super::{DetailError, DetailNote};
use crate::clt::{CltLaminate, PressureVesselInput};
use crate::failure::{default_criterion_registry, MAX_STRESS_ID};
use crate::model::{Laminate, Layer, Material};
use std::collections::HashMap;
use std::f64::consts::PI;

const EXAMPLE: [f64; 8] = [45.0, -45.0, 0.0, 90.0, 90.0, 0.0, -45.0, 45.0];

fn stack(p: [f64; 4], thickness: f64, angles: &[f64]) -> (CltLaminate, HashMap<String, Material>) {
    let mut m = Material::new("m", "M", p[0], p[1], p[2], p[3], 0.0);
    (m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) = (1500.0, 1500.0, 40.0, 246.0, 68.0);
    let materials = HashMap::from([("m".to_string(), m)]);
    let mut l = Laminate::new("l", "L");
    let ply = |angle: &f64| {
        let mut layer = Layer::new("", "p", "m", *angle, thickness);
        layer.criterion_id = Some(MAX_STRESS_ID.to_string());
        layer
    };
    l.layers = angles.iter().map(ply).collect();
    (CltLaminate::new(&l, &materials).unwrap(), materials)
}

fn abd(p: [f64; 4], thickness: f64, angles: &[f64]) -> [[f64; 6]; 6] {
    tube::centred(&stack(p, thickness, angles).0)
}

const T300: [f64; 4] = [181_000.0, 10_300.0, 0.28, 7_170.0];
const ISOTROPIC: [f64; 4] = [70_000.0, 70_000.0, 0.3, 35_000.0 / 1.3];

#[track_caller]
fn close(value: f64, expected: f64, tolerance: f64) {
    assert!((value / expected - 1.0).abs() <= tolerance, "{value} statt {expected}");
}

#[test]
fn single_pairs_of_waves() {
    let isotropic = abd(ISOTROPIC, 1.0, &[0.0]);
    let tube = TubeBuckling::new(&isotropic, 250.0, 500.0);
    let axial = tube.uncoupled(Load::Axial);
    close(axial.load, 165.3270, 1e-6);
    assert_eq!((axial.axial, axial.circumferential), (2, 9));
    close(tube.uncoupled(Load::Lateral).load, 0.034006, 2e-5);
    close(tube.uncoupled(Load::Hydrostatic).load, 0.033342, 2e-5);
    // Without couplings both ways give the same.
    for load in [Load::Axial, Load::Lateral, Load::Hydrostatic] {
        let mode = tube.critical(load).unwrap();
        close(mode.load, tube.uncoupled(load).load, 1e-7);
        assert_eq!(mode.circumferential, tube.uncoupled(load).circumferential);
    }
    let example = abd(T300, 0.125, &EXAMPLE);
    close(TubeBuckling::new(&example, 50.0, 1000.0).uncoupled(Load::Axial).load, 472.106, 2e-6);
}

/// The ring elements of `ring_elements.py` in eLamX's repository use neither
/// this shell theory nor the ABD matrix. The difference is that z/r is
/// neglected here.
#[test]
fn buckling_loads_match_ring_elements() {
    let mut count = 0;
    for line in include_str!("../../tests/golden/java/tubes.csv").lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = line.split(';').collect();
        let number = |i: usize| c[i].parse::<f64>().unwrap();
        let angles: Vec<f64> = c[7].split(' ').map(|a| a.parse().unwrap()).collect();
        let abd = abd([number(2), number(3), number(4), number(5)], number(6), &angles);
        let load = match c[1] {
            "AXIAL" => Load::Axial,
            "LATERAL" => Load::Lateral,
            "HYDROSTATIC" => Load::Hydrostatic,
            "TORSION_POSITIVE" => Load::TorsionPositive,
            "TORSION_NEGATIVE" => Load::TorsionNegative,
            other => panic!("{other}"),
        };
        let mode = TubeBuckling::new(&abd, number(8), number(9)).critical(load).unwrap();
        assert!((mode.load / number(10) - 1.0).abs() < 0.012, "{line}: {}", mode.load);
        assert_eq!(mode.circumferential, number(11) as i64, "{line}");
        count += 1;
    }
    assert_eq!(count, 30);
}

#[test]
fn limits_of_long_tubes() {
    let isotropic = abd(ISOTROPIC, 1.0, &[0.0]);
    let buckling = |r: f64, length: f64, load: Load| TubeBuckling::new(&isotropic, r, length).critical(load).unwrap().load;
    // A ring under external pressure: p r³/D = 3.
    close(buckling(100.0, 100_000.0, Load::Lateral) * 1e6 * 12.0 * 0.91 / 70_000.0, 3.0, 1e-3);
    // Euler's column.
    close(buckling(25.0, 2000.0, Load::Axial), PI * PI * 70_000.0 * 625.0 / (2.0 * 4e6), 5e-3);
}

#[test]
fn torsion_depends_on_its_direction() {
    let example = abd(T300, 0.125, &EXAMPLE);
    let tube = TubeBuckling::new(&example, 50.0, 1000.0);
    let area = 2.0 * PI * 2500.0;
    let positive = tube.critical(Load::TorsionPositive).unwrap().load * area;
    close(positive, 1_084_306.0, 2e-3);
    close(tube.critical(Load::TorsionNegative).unwrap().load * area, 1_190_754.0, 2e-3);
    let mirrored = abd(T300, 0.125, &EXAMPLE.map(|angle| if angle == 90.0 { angle } else { -angle }));
    let mirrored = TubeBuckling::new(&mirrored, 50.0, 1000.0).critical(Load::TorsionNegative).unwrap();
    close(mirrored.load * area, positive, 1e-7);
}

fn run(input: &PressureVesselInput) -> Result<TubeResult, DetailError> {
    let (laminate, materials) = stack(T300, 0.125, &EXAMPLE);
    tube::calculate(&laminate, &materials, &default_criterion_registry(), input)
}

fn loads(axial_force: f64, bending_moment: f64, torque: f64, pressure: f64) -> PressureVesselInput {
    PressureVesselInput { pressure, radius: 50.0, axial_force, bending_moment, torque, length: Some(1000.0), ..Default::default() }
}

#[test]
fn the_example_of_the_specification() {
    let result = run(&loads(-20_000.0, 1e6, 5e5, 0.0)).unwrap();
    close(result.tension.loads.n_x, 63.662, 1e-5);
    close(result.compression.as_ref().unwrap().loads.n_x, -190.986, 1e-5);
    close(result.ea, 2.18893e7, 1e-5);
    close(result.ei, 2.73616e10, 1e-5);
    close(result.gj, 2.11118e10, 1e-5);
    let kinds: Vec<TubeLoad> = result.shares.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [TubeLoad::Axial, TubeLoad::Bending, TubeLoad::Torsion]);
    close(result.shares[0].knock_down, 0.663796, 2e-6);
    close(result.shares[1].knock_down, 0.727230, 2e-6);
    let details = result.details.buckling.as_ref().unwrap();
    close(details.torsion.as_ref().unwrap().allowable[2], 766_264.0, 2e-6);
    close(details.simple, 0.815320, 2e-6);
    close(result.buckling_reserve_factor.unwrap(), 0.79086, 1e-3);
    assert_eq!(result.reserve_factor, result.buckling_reserve_factor.unwrap());
}

#[test]
fn both_sides_are_checked_and_missing_buckling_is_named() {
    let plus = run(&loads(0.0, 1e6, 0.0, 0.0)).unwrap();
    assert_eq!(plus.reserve_factor, run(&loads(0.0, -1e6, 0.0, 0.0)).unwrap().reserve_factor);
    let twice = run(&loads(0.0, 2e6, 0.0, 0.0)).unwrap();
    close(twice.strength_reserve_factor * 2.0, plus.strength_reserve_factor, 1e-9);
    close(twice.buckling_reserve_factor.unwrap() * 2.0, plus.buckling_reserve_factor.unwrap(), 1e-9);
    let short = run(&PressureVesselInput { length: None, ..loads(0.0, 1e6, 0.0, 0.0) }).unwrap();
    assert!(short.buckling_reserve_factor.is_none() && short.notes.contains(&DetailNote::NoLength));
    // Tension and internal pressure do not buckle.
    let pulled = run(&loads(1000.0, 0.0, 0.0, 1.0)).unwrap();
    assert!(pulled.buckling_reserve_factor.is_none() && pulled.notes.is_empty() && pulled.compression.is_none());
}

#[test]
fn what_is_no_tube_is_refused() {
    let base = loads(-1.0, 0.0, 0.0, 0.0);
    assert_eq!(run(&PressureVesselInput { radius: 0.5, ..base }).unwrap_err(), DetailError::TubeRadius);
    for length in [0.0, -1.0, f64::NAN] {
        let error = run(&PressureVesselInput { length: Some(length), ..base }).unwrap_err();
        assert_eq!(error, DetailError::Value { field: "length".into() });
    }
    // The vessel does not leave out loads it does not know.
    let (laminate, materials) = stack(T300, 0.125, &EXAMPLE);
    assert!(crate::clt::calculate_pressure_vessel(&laminate, &materials, &default_criterion_registry(), &base).is_err());
}

/// eLamX's constraint for the optimisation: strength and buckling.
#[test]
fn the_constraint_counts_buckling() {
    use crate::optimization::Constraint;
    let (laminate, materials) = stack(T300, 0.125, &EXAMPLE);
    let registry = default_criterion_registry();
    let input = loads(-20_000.0, 1e6, 5e5, 0.0);
    let factor = |constraint: Constraint| constraint.reserve_factor(&laminate, &materials, &registry);
    assert_eq!(factor(Constraint::Tube { input }), Some(run(&input).unwrap().reserve_factor));
    assert_eq!(factor(Constraint::Tube { input: PressureVesselInput { length: None, ..input } }), None);
    assert_eq!(factor(Constraint::PressureVessel { input }), None);
}
