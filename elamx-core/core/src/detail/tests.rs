//! Textbook values, limits and equilibrium. The comparison with eLamX is in
//! `tests/java_details.rs`.

use super::bolted_joint::{self, BoltCheck, BoltedJointInput, BoltedPartner, Fastener};
use super::bonded_joint::{self, BondedJointInput, BondedJointResult, LapType};
use super::local_buckling::{both_edges_orthotropic, Strip};
use super::notch::{self, HoleStress, NotchInput, NotchMethod};
use super::profile::{self, ProfileInput, ProfileResult, ProfileShape, ProfileSide, WallPart};
use super::{DetailError, DetailNote};
use crate::clt::CltLaminate;
use crate::cutout::{self, CutoutGeometry, CutoutInput};
use crate::failure::{default_criterion_registry, MAX_STRESS_ID};
use crate::model::{Laminate, Layer, Material};
use crate::plate::{StiffenerDirection, StiffenerGeometry};
use std::collections::HashMap;
use std::f64::consts::PI;

const QUASI_ISOTROPIC: [f64; 8] = [0.0, 45.0, -45.0, 90.0, 90.0, -45.0, 45.0, 0.0];
const CROSS_PLY: [f64; 8] = [0.0, 90.0, 90.0, 0.0, 0.0, 90.0, 90.0, 0.0];

fn stack(material: [f64; 5], thickness: f64, angles: &[f64]) -> (CltLaminate, HashMap<String, Material>) {
    let [e1, e2, nu, g, rho] = material;
    let materials = HashMap::from([("m".to_string(), Material::new("m", "M", e1, e2, nu, g, rho))]);
    let mut l = Laminate::new("l", "L");
    let ply = |(i, angle): (usize, &f64)| {
        let mut layer = Layer::new(i.to_string(), "p", "m", *angle, thickness);
        layer.criterion_id = Some(MAX_STRESS_ID.to_string());
        layer
    };
    l.layers = angles.iter().enumerate().map(ply).collect();
    (CltLaminate::new(&l, &materials).unwrap(), materials)
}

fn t300(thickness: f64, angles: &[f64]) -> CltLaminate {
    stack([181_000.0, 10_300.0, 0.28, 7_170.0, 1.6e-9], thickness, angles).0
}

fn isotropic(e: f64, nu: f64, thickness: f64) -> CltLaminate {
    stack([e, e, nu, e / (2.0 * (1.0 + nu)), 1.0e-9], thickness, &[0.0]).0
}

#[track_caller]
fn near(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value} statt {expected}");
}

fn hole(diameter: f64, method: NotchMethod, distance: f64) -> CutoutInput {
    CutoutInput {
        geometry: CutoutGeometry::Circular { a: diameter },
        n_x: 100.0,
        notch: NotchInput { strength0: Some(500.0), method, distance: Some(distance), width: None },
        ..Default::default()
    }
}

#[test]
fn the_stress_at_and_ahead_of_the_hole() {
    let ud = stack([140_000.0, 10_000.0, 0.3, 5_000.0, 0.0], 0.125, &[0.0, 0.0]).0;
    near(HoleStress::new(&ud).unwrap().stress(1.0), 6.9062098, 1e-6);
    near(HoleStress::new(&isotropic(70_000.0, 0.3, 1.0)).unwrap().stress(1.0), 3.0, 1e-6);
    for (angles, edge, ahead) in [
        (QUASI_ISOTROPIC, 3.0, [2.177010, 1.755859, 1.518519, 1.218750]),
        (CROSS_PLY, 4.9150485, [2.120742, 1.641405, 1.432955, 1.193867]),
    ] {
        let field = HoleStress::new(&t300(0.125, &angles)).unwrap();
        near(field.stress(1.0), edge, 1e-6);
        for (distance, stress) in [0.5, 1.0, 1.5, 3.0].iter().zip(ahead) {
            near(field.stress(1.0 + distance / 3.0), stress, 2e-6);
        }
    }
}

#[test]
fn the_average_is_the_integral_of_the_stress() {
    let field = HoleStress::new(&t300(0.125, &[20.0, -50.0, -50.0, 20.0])).unwrap();
    let n = 2000;
    let weight = |i: usize| if i == 0 || i == n { 1.0 } else if i.is_multiple_of(2) { 2.0 } else { 4.0 };
    let sum: f64 = (0..=n).map(|i| weight(i) * field.stress(1.0 + i as f64 / n as f64)).sum();
    near(field.average(2.0), sum / (3 * n) as f64, 1e-10);
}

#[test]
fn notched_strengths_and_their_limits() {
    let (quasi, cross) = (t300(0.125, &QUASI_ISOTROPIC), t300(0.125, &CROSS_PLY));
    let ratio = |l: &CltLaminate, d, method, distance| notch::calculate(l, &hole(d, method, distance)).unwrap().ratio;
    near(ratio(&quasi, 6.0, NotchMethod::Psc, 1.0), 0.5695217, 1e-6);
    near(ratio(&quasi, 6.0, NotchMethod::Asc, 3.81), 0.6327884, 1e-6);
    near(ratio(&cross, 6.0, NotchMethod::Psc, 1.016), 0.6126593, 1e-6);
    near(ratio(&cross, 6.0, NotchMethod::Asc, 3.81), 0.6318078, 1e-6);
    for method in NotchMethod::ALL {
        near(ratio(&cross, 1e-6, method, 1.0), 1.0, 1e-6);
        near(ratio(&cross, 1e7, method, 1.0), 1.0 / 4.9150485, 1e-5);
    }
    for (by_diameter, factor) in [(2.0, 1.41667), (3.0, 1.14815), (4.0, 1.07639), (6.0, 1.03148)] {
        near(notch::width_factor(6.0, Some(6.0 * by_diameter)), factor, 5e-6);
    }
    let mut input = hole(6.0, NotchMethod::Psc, 1.0);
    input.notch.width = Some(12.0);
    let result = notch::calculate(&quasi, &input).unwrap();
    near(result.strength, 500.0 * 0.5695217 / 1.4166667, 1e-4);
    // One millimetre thick, 100 N/mm.
    near(result.reserve_factor.unwrap(), result.strength / 100.0, 1e-12);
    assert_eq!(result.notes, [DetailNote::NarrowPlate]);
    input = hole(6.0, NotchMethod::Psc, 1.0);
    input.n_x = -200.0;
    let pressed = notch::calculate(&cross, &input).unwrap();
    near(pressed.reserve_factor.unwrap(), 500.0 * 0.6092342 / 200.0, 1e-5);
    assert_eq!(pressed.notes, [DetailNote::CompressionStrength]);
}

#[test]
fn a_distance_is_found_from_a_measured_strength() {
    let cross = t300(0.125, &CROSS_PLY);
    for method in NotchMethod::ALL {
        let mut input = hole(6.0, method, 1.7);
        input.notch.width = Some(30.0);
        let measured = notch::calculate(&cross, &input).unwrap().strength;
        near(notch::calibrate_distance(&cross, &input, measured).unwrap(), 1.7, 1e-9);
        for impossible in [500.0, 50.0] {
            let error = notch::calibrate_distance(&cross, &input, impossible).unwrap_err();
            assert!(matches!(error, DetailError::NotCalibrated { lowest, highest } if lowest > 50.0 && highest < 500.0));
        }
    }
}

#[test]
fn it_says_why_there_is_no_notched_strength() {
    let cross = t300(0.125, &CROSS_PLY);
    let error = |l: &CltLaminate, change: &dyn Fn(&mut CutoutInput)| {
        let mut input = hole(6.0, NotchMethod::Psc, 1.0);
        change(&mut input);
        notch::calculate(l, &input).unwrap_err()
    };
    let missing = DetailError::Missing { fields: vec!["strength0".into()] };
    assert_eq!(error(&cross, &|i| i.notch.strength0 = None), missing);
    assert_eq!(error(&cross, &|i| i.n_xy = 1.0), DetailError::NotUniaxial);
    assert_eq!(error(&cross, &|i| i.m_x = 1.0), DetailError::NotUniaxial);
    assert_eq!(error(&cross, &|i| i.notch.width = Some(6.0)), DetailError::PlateWidth);
    assert_eq!(error(&cross, &|i| i.geometry = CutoutGeometry::Square { a: 6.0, terms: 5 }), DetailError::NoCircle);
    assert_eq!(error(&t300(0.125, &[0.0, 90.0]), &|_| ()), DetailError::Unsymmetric);
    assert_eq!(error(&cross, &|i| i.notch.distance = Some(0.0)), DetailError::Value { field: "distance".into() });
    let mut unloaded = hole(6.0, NotchMethod::Psc, 1.0);
    unloaded.n_x = 0.0;
    let result = notch::calculate(&cross, &unloaded).unwrap();
    assert_eq!((result.reserve_factor, result.notes), (None, vec![DetailNote::NoLoad]));
}

/// Plies at an angle move the largest stress along the edge away from where the
/// criterion looks, balanced or not. eLamX (Java) keeps silent. The factor and
/// the place at 30 and 45 degrees are also those of Lekhnitskii's solution.
#[test]
fn a_larger_stress_elsewhere_on_the_edge_is_told() {
    let ply = |angles: &[f64]| stack([141_000.0, 9_340.0, 0.35, 4_500.0, 0.0], 0.125, angles).0;
    let told = |laminate: &CltLaminate| {
        let result = notch::calculate(laminate, &hole(6.0, NotchMethod::Psc, 1.0)).unwrap();
        result.notes.iter().find_map(|n| match n {
            DetailNote::OffAxisPeak { factor } => Some(*factor),
            _ => None,
        })
    };
    assert_eq!(told(&t300(0.125, &QUASI_ISOTROPIC)), None);
    assert_eq!(told(&t300(0.125, &CROSS_PLY)), None);
    for (angles, factor, alpha) in [
        (&[30.0, 30.0][..], 2.34, 114.8),
        (&[45.0, -45.0, -45.0, 45.0], 1.65, 53.5),
        (&[60.0, 60.0], 3.01 / 2.37, 157.0),
    ] {
        let laminate = ply(angles);
        near(told(&laminate).unwrap(), factor, 0.006);
        let unit = CutoutInput { n_x: 1.0, geometry: CutoutGeometry::Circular { a: 6.0 }, ..Default::default() };
        let edge = cutout::calculate_symmetric(&laminate, &unit).unwrap();
        // The field repeats after half a turn; mirrored for a balanced stack.
        let found = edge.peak_n_theta_alpha % 180.0;
        let mirrored = if angles.len() == 4 { 180.0 - found } else { found };
        assert!((found - alpha).abs() < 1.0 || (mirrored - alpha).abs() < 1.0, "{found} statt {alpha}");
        if angles[0] == 60.0 {
            near(edge.peak_n_theta, -3.01, 0.01);
            near(HoleStress::new(&laminate).unwrap().stress(1.0), 2.37, 0.01);
        }
    }
}

fn bolts(load: f64, bolts: usize) -> BoltedJointInput {
    BoltedJointInput {
        load: Some(load),
        bolts,
        pitch_width: 24.0,
        pitch_length: 24.0,
        edge_distance: 24.0,
        relief_c: 0.269,
        ..Default::default()
    }
}

fn with_allowables(input: BoltedJointInput) -> BoltedJointInput {
    BoltedJointInput {
        allow_tension: Some(500.0),
        allow_bearing: Some(400.0),
        allow_shearout: Some(60.0),
        allow_bolt_shear: Some(450.0),
        ..input
    }
}

/// Very stiff and very soft bolts, different parts: the sum and the fit of the
/// displacements in every bay.
#[test]
fn the_bolts_share_the_load() {
    let two = bolted_joint::distribute(2, 2.0e5, 1.0e5, 1.0e5, 7000.0);
    near(two[0], 3000.0, 1e-9);
    near(two[1], 4000.0, 1e-9);
    let three = bolted_joint::distribute(3, 2.0e5, 2.0e5, 1.0e5, 9000.0);
    three.iter().zip([3375.0, 2250.0, 3375.0]).for_each(|(a, b)| near(*a, b, 1e-9));
    assert_eq!(bolted_joint::distribute(1, 1.0, 1.0, 1.0, 500.0), [500.0]);
    let (k1, k2) = (3.0e5, 7.0e4);
    for n in 2..=bolted_joint::MAX_BOLTS {
        for bolt in [1e-3, 1e5, 1e9] {
            let loads = bolted_joint::distribute(n, k1, k2, bolt, 1000.0);
            near(loads.iter().sum(), 1000.0, 1e-9);
            let mut other = 0.0;
            for pair in loads.windows(2) {
                other += pair[0];
                near(pair[1] - pair[0], bolt * (other / k2 - (1000.0 - other) / k1), 1e-6 * (bolt / k2).max(1.0));
            }
        }
    }
}

#[test]
fn bolt_flexibility_and_stress_concentration() {
    near(bolted_joint::flexibility(Fastener::MetalBolted, 1, 6.0, 110e3, [5.0; 2], [70e3; 2]), 2.00111e-5, 5e-11);
    near(bolted_joint::flexibility(Fastener::CompositeBolted, 1, 6.0, 110e3, [4.0; 2], [55e3; 2]), 3.64227e-5, 5e-11);
    near(bolted_joint::loaded_hole_factor(4.0, 1.0), 4.1, 1e-12);
    near(bolted_joint::loaded_hole_factor(4.0, 3.0), 4.1, 1e-12);
    near(bolted_joint::loaded_hole_factor(4.0, 0.5), 4.55, 1e-12);
    near(bolted_joint::open_hole_factor(4.0), 2.421875, 1e-12);
}

#[test]
fn a_whole_bolted_joint() {
    let part = isotropic(54_300.0, 0.3, 4.0);
    let result = bolted_joint::calculate(&part, None, &with_allowables(bolts(7200.0, 3))).unwrap();
    for (values, expected, tolerance) in [
        (&result.loads, [2492.38654, 2215.22691, 2492.38654], 1e-5),
        (&result.bypass, [4707.61346, 2492.38654, 0.0], 1e-5),
        (&result.checks[0].stresses, [153.8749, 104.2804, 63.4832], 5e-5),
    ] {
        values.iter().zip(expected).for_each(|(a, b)| near(*a, b, tolerance));
    }
    near(result.checks[1].stresses[0], 103.84944, 1e-5);
    near(result.checks[2].stresses[0], 12.98118, 1e-5);
    near(result.checks[3].stresses[0], 88.15014, 1e-5);
    let critical = result.critical.unwrap();
    assert_eq!((critical.check, critical.bolt), (BoltCheck::NetTension, 1));
    near(critical.reserve_factor, 500.0 / 153.8749, 1e-5);
    // Only this laminate and the bolt are checked; that is always said last.
    assert_eq!(result.notes.last(), Some(&DetailNote::ScopeSingle));

    let single = BoltedJointInput { diameter: 5.0, allow_bearing: Some(772.0), ..bolts(12_451.0, 1) };
    let result = bolted_joint::calculate(&isotropic(54_300.0, 0.3, 7.62), Some(&part), &single).unwrap();
    near(result.checks[1].stresses[0], 326.7979, 1e-4);
    near(result.critical.unwrap().reserve_factor, 2.36232, 1e-5);

    // Two laps of half the thickness are as stiff as the part between them.
    let laps = BoltedJointInput { shear_planes: 2, partner: BoltedPartner::Plate { e: 54_300.0, t: 2.0 }, ..bolts(9000.0, 3) };
    let result = bolted_joint::calculate(&part, None, &laps).unwrap();
    near(result.loads[0], result.loads[2], 1e-9);
    assert_eq!(result.notes.last(), Some(&DetailNote::ScopePlate));
}

#[test]
fn a_missing_strength_is_neither_zero_nor_fulfilled() {
    let part = isotropic(54_300.0, 0.3, 4.0);
    let none = bolted_joint::calculate(&part, None, &bolts(7200.0, 2)).unwrap();
    assert_eq!(none.critical, None);
    assert!(none.checks.iter().all(|c| c.reserve_factors.is_none()));
    let missing = |note: &DetailNote| match note {
        DetailNote::Missing { fields } => fields.len(),
        _ => 0,
    };
    assert_eq!(missing(&none.notes[0]), 4);
    let one = bolted_joint::calculate(&part, None, &BoltedJointInput { allow_bearing: Some(400.0), ..bolts(7200.0, 2) }).unwrap();
    assert_eq!(missing(&one.notes[0]), 3);
    assert_eq!(one.critical.unwrap().check, BoltCheck::Bearing);

    let pressed = bolted_joint::calculate(&part, None, &with_allowables(bolts(-7200.0, 3))).unwrap();
    assert_eq!(pressed.checks.iter().map(|c| c.check).collect::<Vec<_>>(), [BoltCheck::Bearing, BoltCheck::BoltShear]);
    near(pressed.loads[0], -2492.38654, 1e-5);
    near(pressed.checks[0].stresses[0], 103.84944, 1e-5);
}

#[test]
fn impossible_bolted_joints_are_refused() {
    let part = isotropic(54_300.0, 0.3, 4.0);
    let error = |input: BoltedJointInput| bolted_joint::calculate(&part, None, &input).unwrap_err();
    let good = || bolts(1000.0, 2);
    assert_eq!(error(BoltedJointInput { pitch_width: 6.0, ..good() }), DetailError::PitchWidth);
    assert_eq!(error(BoltedJointInput { edge_distance: 5.9, ..good() }), DetailError::EdgeDistance);
    assert_eq!(error(BoltedJointInput { pitch_length: 11.9, ..good() }), DetailError::PitchLength);
    assert_eq!(error(BoltedJointInput { pitch_width: 73.0, ..good() }), DetailError::EdgeByWidth);
    assert_eq!(error(BoltedJointInput { load: None, ..good() }), DetailError::NoLoad);
    assert_eq!(error(BoltedJointInput { load: Some(0.0), ..good() }), DetailError::NoLoad);
    let value = |field: &str| DetailError::Value { field: field.into() };
    assert_eq!(error(BoltedJointInput { bolts: 0, ..good() }), value("bolts"));
    assert_eq!(error(BoltedJointInput { bolts: 11, ..good() }), value("bolts"));
    assert_eq!(error(BoltedJointInput { shear_planes: 3, ..good() }), value("shear_planes"));
    assert_eq!(error(BoltedJointInput { relief_c: 1.1, ..good() }), value("relief_c"));
    assert_eq!(error(BoltedJointInput { diameter: f64::NAN, ..good() }), value("diameter"));
    let elsewhere = BoltedPartner::Laminate { uuid: "x".into() };
    assert_eq!(error(BoltedJointInput { partner: elsewhere, ..good() }), DetailError::MissingLaminate { uuid: "x".into() });
}

fn bond(joint_type: LapType, load: f64, overlap: f64) -> BondedJointInput {
    BondedJointInput { joint_type, load: Some(load), overlap, adhesive_e: Some(2800.0), adhesive_g: Some(1000.0), ..Default::default() }
}

fn single_lap(laminate: &CltLaminate, load: f64, overlap: f64) -> BondedJointResult {
    bonded_joint::calculate(laminate, None, &bond(LapType::Single, load, overlap)).unwrap()
}

/// Over the overlap; the places are at -L/2 cos(phi).
fn along(positions: &[f64], values: &[f64]) -> f64 {
    let n = positions.len() - 1;
    let weight = |i: usize| if i.is_multiple_of(2) { 2.0 } else { 4.0 };
    let sum: f64 = (1..n).map(|i| weight(i) * values[i] * (PI * i as f64 / n as f64).sin()).sum();
    sum * PI / (3 * n) as f64 * positions[n]
}

#[test]
fn single_and_double_laps() {
    let aluminium = isotropic(70_000.0, 0.33, 1.6);
    for [overlap, k, shear, peel] in [
        [12.7, 0.70779, 26.0179, 35.5021],
        [25.0, 0.53749, 21.5412, 27.0969],
        [50.0, 0.34303, 16.4322, 17.4647],
    ] {
        let result = single_lap(&aluminium, 100.0, overlap);
        near(result.moment_factor.unwrap(), k, 5e-6);
        near(result.max_shear, shear, 5e-5);
        near(result.max_peel.unwrap(), peel, 5e-5);
        near(result.mean_shear, 100.0 / overlap, 1e-12);
    }
    let laminate = single_lap(&t300(0.25, &QUASI_ISOTROPIC), 200.0, 25.0);
    near(laminate.moment_factor.unwrap(), 0.60047, 5e-6);
    near(laminate.max_shear, 36.0583, 5e-5);
    near(laminate.max_peel.unwrap(), 41.5540, 5e-5);

    let double = |t: f64| {
        let input = BondedJointInput { partner: Some("p".into()), ..bond(LapType::Double, 100.0, 25.0) };
        bonded_joint::calculate(&isotropic(70_000.0, 0.3, 4.0), Some(&isotropic(70_000.0, 0.3, t)), &input).unwrap()
    };
    near(double(2.0).shear[0], 6.69831, 5e-6);
    near(double(2.0).max_shear, 6.69831, 5e-6);
    assert_eq!(double(2.0).peel, None);
    near(double(1.0).shear[0], 5.4615, 5e-5);
    near(double(1.0).shear[120], 10.9139, 5e-5);
}

/// The adhesive carries exactly the load, and the peel stress balances the
/// shear force of the part.
#[test]
fn a_bond_is_in_equilibrium() {
    let aluminium = isotropic(70_000.0, 0.33, 1.6);
    for overlap in [2.0, 12.7, 25.0, 50.0] {
        let single = single_lap(&aluminium, 100.0, overlap);
        near(along(&single.positions, &single.shear), 100.0, 1e-4);
        let v = 2.0 * 100.0 * 0.9 * (1.0 - single.moment_factor.unwrap()) / overlap;
        near(along(&single.positions, single.peel.as_ref().unwrap()), v, 2e-4 * v);
        let double = bonded_joint::calculate(&aluminium, None, &bond(LapType::Double, 100.0, overlap)).unwrap();
        near(along(&double.positions, &double.shear), 50.0, 1e-4);
    }
}

#[test]
fn extreme_bonds_stay_finite_and_impossible_ones_are_refused() {
    let part = isotropic(70_000.0, 0.33, 1.6);
    for overlap in [0.1, 1e4, 1e6] {
        for bond_thickness in [0.01, 5.0] {
            for joint_type in LapType::ALL {
                let input = BondedJointInput { bond_thickness, ..bond(joint_type, 1000.0, overlap) };
                let result = bonded_joint::calculate(&part, None, &input).unwrap();
                assert!(result.shear.iter().all(|v| v.is_finite()));
            }
        }
    }
    let error = |l: &CltLaminate, input: BondedJointInput| bonded_joint::calculate(l, None, &input).unwrap_err();
    assert_eq!(error(&part, bond(LapType::Single, 0.0, 25.0)), DetailError::NoLoad);
    assert_eq!(error(&part, bond(LapType::Single, -100.0, 25.0)), DetailError::Compression);
    let missing = |fields: &[&str]| DetailError::Missing { fields: fields.iter().map(|f| f.to_string()).collect() };
    let bare = |joint_type| BondedJointInput { joint_type, load: Some(100.0), ..Default::default() };
    assert_eq!(error(&part, bare(LapType::Single)), missing(&["adhesive_e", "adhesive_g"]));
    // The double lap goes without Young's modulus.
    assert_eq!(error(&part, bare(LapType::Double)), missing(&["adhesive_g"]));
    assert!(bonded_joint::calculate(&part, None, &BondedJointInput { adhesive_g: Some(1e3), ..bare(LapType::Double) }).is_ok());
    assert_eq!(error(&t300(0.25, &[0.0, 90.0]), bond(LapType::Single, 100.0, 25.0)), DetailError::Unsymmetric);
    let thick = BondedJointInput { bond_thickness: 5.1, ..bond(LapType::Single, 100.0, 25.0) };
    assert_eq!(error(&part, thick), DetailError::Value { field: "bond_thickness".into() });
}

fn section(shape: ProfileShape, height: f64, top: f64, bottom: f64) -> ProfileInput {
    ProfileInput { shape, web_height: height, flange_width_top: top, flange_width_bottom: bottom, length: 1000.0, ..Default::default() }
}

fn calc(web: &CltLaminate, flange: Option<&CltLaminate>, input: &ProfileInput) -> Result<ProfileResult, DetailError> {
    // Without strengths: those are compared with eLamX.
    let (_, materials) = stack([181_000.0, 10_300.0, 0.28, 7_170.0, 1.6e-9], 1.0, &[0.0]);
    profile::calculate(web, flange, input, &materials, &default_criterion_registry())
}

fn wall(result: &ProfileResult, part: WallPart) -> (&profile::WallResult, &profile::WallStep) {
    result.walls.iter().zip(&result.steps).find(|(w, _)| w.part == part).unwrap()
}

#[test]
fn stiffnesses_of_isotropic_and_laminated_sections() {
    // E = 1000 and nu = 0, so that E A/E is exactly the area.
    let sheet = isotropic(1000.0, 0.0, 2.0);
    let i = calc(&sheet, None, &section(ProfileShape::I, 98.0, 50.0, 50.0)).unwrap();
    near(i.ea / 1000.0, 396.0, 1e-9);
    near(i.ei_y / 1000.0, 637_132.0, 1e-6);
    near(i.ei_z / 1000.0, 41_732.0, 1e-6);
    near(i.gj / 500.0, 528.0, 1e-9);
    near(i.mass, 396.0e-9, 1e-18);
    let box_ = calc(&sheet, None, &section(ProfileShape::Box, 98.0, 48.0, 1.0)).unwrap();
    near(box_.gj / 500.0, 606_236.0, 0.5);
    near(box_.ei_y / 1000.0, 774_786.67, 0.01);
    let rect = calc(&sheet, None, &section(ProfileShape::Rect, 60.0, 1.0, 1.0)).unwrap();
    near(rect.ei_y / 1000.0, 36_000.0, 1e-6);
    near(rect.ei_z / 1000.0, 40.0, 1e-9);
    assert_eq!(rect.walls[0].buckling_load, None);

    let angle = calc(&isotropic(1000.0, 0.0, 1.0), None, &section(ProfileShape::L, 40.0, 1.0, 40.0)).unwrap();
    near(angle.ei_min, angle.ei_y - angle.ei_yz.abs(), 1e-6 * angle.ei_y);
    near(angle.y, 10.0, 1e-9);
    near(angle.z, -10.0, 1e-9);

    let cfrp = calc(&t300(0.125, &QUASI_ISOTROPIC), None, &section(ProfileShape::I, 98.0, 50.0, 50.0)).unwrap();
    near(cfrp.ea, 1.37957967e7, 10.0);
    near(cfrp.ei_y, 2.21949705e10, 1e4);
    near(cfrp.ei_z, 1.45252969e9, 1e3);
    near(cfrp.gj, 1.39027718e6, 10.0);
    near(cfrp.column_load, PI * PI * 1.45252969e9 / 1e6, 0.05);
}

/// With D16 and D26; without them the web would be 5 % and the flange 9 % on
/// the unsafe side. The value of the web and the bound of the flange come from
/// a strip finite element calculation.
#[test]
fn walls_buckle_with_bending_and_twisting_coupled() {
    let result = calc(&t300(0.125, &QUASI_ISOTROPIC), None, &section(ProfileShape::I, 98.0, 50.0, 50.0)).unwrap();
    let (web, step) = wall(&result, WallPart::Web);
    near(web.buckling_load.unwrap(), 21.0562, 5e-5);
    near(step.orthotropic.unwrap(), 22.1275, 5e-5);
    let (flange, step) = wall(&result, WallPart::TopLeft);
    let load = flange.buckling_load.unwrap();
    assert!(load < 33.895 && load > 0.99 * 33.895, "{load}");
    near(step.orthotropic.unwrap(), 37.2011, 5e-5);

    let strip = Strip::new();
    let d = |d11: f64, d22: f64, d12: f64, d66: f64, d16: f64, d26: f64| vec![vec![d11, d12, d16], vec![d12, d22, d26], vec![d16, d26, d66]];
    // Textbook: k = 4.
    let bending = 70_000.0 / (12.0 * 0.91);
    let plate = d(bending, bending, 0.3 * bending, 0.35 * bending, 0.0, 0.0);
    near(strip.buckling_load(&plate, 50.0), 4.0 * PI * PI * bending / 2500.0, 1e-6);
    let straight = d(9e4, 1e4, 3e3, 4e3, 0.0, 0.0);
    near(strip.buckling_load(&straight, 37.0), both_edges_orthotropic(&straight, 37.0), 1e-8);
    let coupled = |sign: f64| strip.buckling_load(&d(9e4, 1e4, 3e3, 4e3, sign * 8e3, sign * 2e3), 37.0);
    near(coupled(1.0), coupled(-1.0), 1e-8);
    assert!(coupled(1.0) < strip.buckling_load(&straight, 37.0));
}

/// The forces in the walls add up to the loads, also with a mixed stiffness
/// and two different laminates.
#[test]
fn a_profile_is_in_equilibrium() {
    let web = t300(0.125, &QUASI_ISOTROPIC);
    let flange = stack([140_000.0, 9_000.0, 0.3, 4_600.0, 0.0], 0.4, &[0.0, 90.0, 0.0]).0;
    for shape in ProfileShape::ALL {
        let input = ProfileInput { force_n: -5000.0, moment_y: 3e5, moment_z: -1e5, torque: 2e4, ..section(shape, 60.0, 40.0, 25.0) };
        let result = calc(&web, Some(&flange), &input).unwrap();
        let [mut n, mut my, mut mz, mut torque] = [0.0; 4];
        for w in &result.walls {
            let b = (w.y2 - w.y1).hypot(w.z2 - w.z1);
            let moment = |a: f64, b: f64| w.n1 * (2.0 * a + b) + w.n2 * (a + 2.0 * b);
            n += b * (w.n1 + w.n2) / 2.0;
            my += b / 6.0 * moment(w.z1 - result.z, w.z2 - result.z);
            mz += b / 6.0 * moment(w.y1 - result.y, w.y2 - result.y);
            torque += (w.y1 * w.z2 - w.y2 * w.z1).abs() * w.shear;
        }
        near(n, -5000.0, 1e-6);
        // The rest is carried by the bending of the thin walls themselves.
        if shape != ProfileShape::Rect {
            near(my, 3e5, 0.01 * 3e5);
            near(mz, -1e5, 0.03 * 1e5);
        }
        if shape.is_closed() {
            near(torque, 2e4, 1e-6);
        }
    }
}

#[test]
fn reserve_factors_of_a_profile_need_loads() {
    let cfrp = t300(0.125, &QUASI_ISOTROPIC);
    let with = |force_n: f64| calc(&cfrp, None, &ProfileInput { force_n, ..section(ProfileShape::I, 98.0, 50.0, 50.0) }).unwrap();
    let unloaded = with(0.0);
    assert_eq!((unloaded.critical, unloaded.notes.len()), (None, 0));
    let pressed = with(-1000.0);
    near(pressed.column_reserve.unwrap(), pressed.column_load / 1000.0, 1e-12);
    near(wall(&pressed, WallPart::Web).0.buckling_reserve.unwrap(), 21.0562 * 0.198, 2e-5);
    // No strengths: no reserve factor but a note.
    assert!(pressed.walls.iter().all(|w| w.strength_reserve.is_none() && w.strength_missing));
    assert_eq!(pressed.notes, [DetailNote::MissingStrength]);
    let pulled = with(1000.0);
    assert_eq!(pulled.column_reserve, None);
    assert!(pulled.walls.iter().all(|w| w.buckling_reserve.is_none()));
}

/// E I, E A and G J stay what they are, and I is taken about the side on the
/// plate, because the plate uses no lever arm.
#[test]
fn a_profile_becomes_a_stiffener() {
    let result = calc(&t300(0.125, &QUASI_ISOTROPIC), None, &section(ProfileShape::Hat, 30.0, 25.0, 20.0)).unwrap();
    let s = result.stiffener;
    near(s.a, 125.0, 1e-9);
    near(s.e * s.a, result.ea, 1e-6);
    near(s.g * s.j, result.gj, 1e-6);
    near(s.e * s.i_own, result.ei_y, 1e-3);
    near(s.rho, 1.6e-9, 1e-18);
    near(s.lower, result.z + 15.5, 1e-9);
    near(s.lower + s.upper, 31.0, 1e-9);
    let made = s.to_stiffener("Hut", StiffenerDirection::X, 100.0, ProfileSide::Lower, 200.0).unwrap();
    let StiffenerGeometry::Direct { e, i, a, .. } = made.geometry else { panic!("{made:?}") };
    near(e * i, result.ei_y + result.ea * s.lower * s.lower, 1e-3);
    assert_eq!((a, made.position, made.name.as_str()), (s.a, 100.0, "Hut"));
    let outside = s.to_stiffener("Hut", StiffenerDirection::X, 100.1, ProfileSide::Upper, 200.0);
    assert_eq!(outside, Err(DetailError::OutsidePlate { limit: 100.0 }));
}

#[test]
fn profiles_that_cannot_be_calculated_are_refused() {
    let (good, bad) = (t300(0.125, &QUASI_ISOTROPIC), t300(0.5, &[0.0, 90.0]));
    let i = ProfileInput::default();
    assert_eq!(calc(&good, Some(&bad), &i), Err(DetailError::Unsymmetric));
    assert_eq!(calc(&bad, Some(&good), &i), Err(DetailError::Unsymmetric));
    // A rectangle has no flanges.
    assert!(calc(&good, Some(&bad), &section(ProfileShape::Rect, 60.0, 1.0, 1.0)).is_ok());
    let value = |field: &str| Err(DetailError::Value { field: field.into() });
    assert_eq!(calc(&good, None, &ProfileInput { length: 0.0, ..i.clone() }), value("length"));
    assert_eq!(calc(&good, None, &ProfileInput { force_n: f64::NAN, ..i.clone() }), value("force_n"));
    let elsewhere = ProfileInput { flange: Some("x".into()), ..i };
    assert_eq!(calc(&good, None, &elsewhere), Err(DetailError::MissingLaminate { uuid: "x".into() }));
    for height in [0.01, 1e5] {
        for width in [0.01, 1e5] {
            for shape in ProfileShape::ALL {
                let input = ProfileInput { torque: 1.0, force_n: -1.0, ..section(shape, height, width, width) };
                let result = calc(&good, None, &input).unwrap();
                assert!(result.column_load > 0.0);
                assert!(result.walls.iter().all(|w| w.buckling_load.is_none_or(|load| load > 0.0)));
            }
        }
    }
}
