//! A thin-walled tube under axial force, bending, torsion and pressure.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_PressureVessel/src/de/
//! elamx/clt/pressurevessel/Tube.java
//!
//! Knock-down factors and interaction by NASA/SP-8007-2020/REV 2, the classical
//! buckling loads from [`super::tube_buckling`]. The linear sum of the shares is
//! safe, because the region without buckling is convex; tension and internal
//! pressure are not counted in favour of it.

use super::tube_buckling::{Load, Mode, TubeBuckling};
use super::{core, DetailError, DetailNote};
use crate::clt::{determine_values, get_layer_results_radial, CltLaminate, LayerResult, Loads, PressureVesselInput, Strains};
use crate::failure::{is_more_critical, CriterionRegistry};
use crate::mathtools::{get_inverse, mat_mult, Matrix};
use crate::model::Material;
use serde::Serialize;
use std::collections::HashMap;
use std::f64::consts::PI;

/// Knock-down for external pressure by SP-8007.
pub(super) const KNOCK_DOWN_PRESSURE: f64 = 0.75;
/// Knock-down for torsion by SP-8007.
pub(super) const KNOCK_DOWN_TORSION: f64 = 0.67;

/// The plies on one side of the tube.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct TubeSide {
    pub loads: Loads,
    pub strains: Strains,
    pub layers: Vec<LayerResult>,
    /// The smallest one. Not a number, `null` in JSON, if that of a ply cannot
    /// be determined; the ply says why.
    pub reserve_factor: f64,
    pub layer_number: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum TubeLoad {
    Axial,
    Bending,
    Torsion,
    Pressure,
}

impl TubeLoad {
    pub(super) fn code(self) -> &'static str {
        match self {
            TubeLoad::Axial => "axial",
            TubeLoad::Bending => "bending",
            TubeLoad::Torsion => "torsion",
            TubeLoad::Pressure => "pressure",
        }
    }
}

/// A load that makes the tube buckle; in N/mm, for external pressure in MPa.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BucklingShare {
    pub kind: TubeLoad,
    pub present: f64,
    /// The classical buckling load.
    pub classic: f64,
    pub knock_down: f64,
    pub allowable: f64,
    /// `present` by `allowable`.
    pub ratio: f64,
    /// Half waves over the length.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub axial_waves: i64,
    /// Waves around the tube.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub circumferential_waves: i64,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct TubeResult {
    pub mean_radius: f64,
    /// The side that bending puts under tension; without bending the only one.
    pub tension: TubeSide,
    /// The side that bending compresses, `None` without bending.
    pub compression: Option<TubeSide>,
    /// Stiffnesses in N and N mm², twist in rad/mm.
    pub ea: f64,
    pub ei: f64,
    pub gj: f64,
    pub twist: f64,
    /// Empty if nothing compresses the wall or the length is missing.
    pub shares: Vec<BucklingShare>,
    pub buckling_reserve_factor: Option<f64>,
    /// The smaller one of both sides.
    pub strength_reserve_factor: f64,
    /// Strength and buckling; the strength alone if there is the note
    /// `no_length`.
    pub reserve_factor: f64,
    pub notes: Vec<DetailNote>,
    #[serde(skip)]
    pub(super) details: TubeDetails,
}

/// What only the raw data show.
#[derive(Debug, Clone, Default)]
pub(super) struct TubeDetails {
    /// n_x of the force, of bending and of pressure, n_y, n_xy.
    pub flows: [f64; 5],
    pub buckling: Option<BucklingDetails>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct BucklingDetails {
    pub phi: f64,
    pub gamma_axial: f64,
    pub gamma_bending: f64,
    /// Classical loads with and without the couplings.
    pub axial: Option<[f64; 2]>,
    pub pressure: Option<[f64; 2]>,
    pub torsion: Option<TorsionDetails>,
    /// Name, half waves over the length and waves around the tube.
    pub modes: Vec<(&'static str, i64, i64)>,
    /// The reserve factor without the couplings, for comparison.
    pub simple: f64,
}

#[derive(Debug, Clone)]
pub(super) struct TorsionDetails {
    /// The formula of SP-8007 holds from 500 on.
    pub validity: f64,
    /// Allowable torques: the one used, that of shell theory, the formula's.
    pub allowable: [f64; 3],
}

pub fn calculate(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    input: &PressureVesselInput,
) -> Result<TubeResult, DetailError> {
    super::check_laminate(laminate)?;
    check(input)?;
    let t = laminate.tges();
    let r = input.mean_radius(t);
    if !(r > 0.5 * t && r.is_finite()) {
        return Err(DetailError::TubeRadius);
    }
    let (p, torque) = (input.pressure, input.torque);
    let moment = input.bending_moment.abs();
    let side = |sign: f64| one_side(laminate, materials, criteria, input, sign);
    let tension = side(1.0)?;
    let compression = if moment == 0.0 { None } else { Some(side(-1.0)?) };

    let force_flow = input.axial_force / (2.0 * PI * r);
    let bending_flow = moment / (PI * r * r);
    let shear_flow = torque / (2.0 * PI * r * r);
    let end_flow = if input.end_caps { 0.5 * p * r } else { 0.0 };
    let a = get_inverse(laminate.a_matrix());
    let gj = 2.0 * PI * r * r * r / a[2][2];

    let abd = centred(laminate);
    let mut notes = Vec::new();
    if r < 10.0 * t {
        notes.push(DetailNote::ThickTube);
    }
    if (0..3).any(|i| (0..3).any(|j| abd[i][j + 3].abs() > 1.0e-9 * abd[0][0] * t)) {
        notes.push(DetailNote::TubeUnsymmetric);
    }
    let mut result = TubeResult {
        mean_radius: r,
        strength_reserve_factor: smaller(&tension, compression.as_ref()),
        reserve_factor: 0.0,
        tension,
        compression,
        ea: 2.0 * PI * r / a[0][0],
        ei: PI * r * r * r / a[0][0],
        gj,
        twist: torque / gj,
        shares: Vec::new(),
        buckling_reserve_factor: None,
        notes,
        details: TubeDetails { flows: [force_flow, bending_flow, end_flow, p * r, shear_flow], buckling: None },
    };
    if input.axial_force < 0.0 || moment > 0.0 || torque != 0.0 || p < 0.0 {
        match input.length {
            Some(length) => {
                buckling(&mut result, &abd, length, input, [(-force_flow).max(0.0), bending_flow, shear_flow])?;
            }
            None => result.notes.push(DetailNote::NoLength),
        }
    }
    let strength = result.strength_reserve_factor;
    result.reserve_factor = match result.buckling_reserve_factor {
        // One that cannot be determined is not to vanish behind the other.
        Some(factor) if !strength.is_nan() => strength.min(factor),
        _ => strength,
    };
    Ok(result)
}

fn check(input: &PressureVesselInput) -> Result<(), DetailError> {
    for (field, value) in [
        ("pressure", input.pressure),
        ("radius", input.radius),
        ("axial_force", input.axial_force),
        ("bending_moment", input.bending_moment),
        ("torque", input.torque),
    ] {
        super::allowed(field, value, true)?;
    }
    super::positive_if_given("length", input.length)?;
    Ok(())
}

/// `sign` is 1 for the side under tension by bending, −1 for the other.
fn one_side(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    input: &PressureVesselInput,
    sign: f64,
) -> Result<TubeSide, DetailError> {
    let mut loads = input.wall_loads(laminate.tges(), sign);
    let mut strains = Strains::default();
    determine_values(laminate, &mut loads, &mut strains, &[false, false, false, true, true, true]);
    if !loads.force_moment_vector().iter().chain(&strains.epsilon_kappa_vector()).all(|v| v.is_finite()) {
        return Err(DetailError::Loads);
    }
    let radius = input.mean_radius(laminate.tges());
    let layers = get_layer_results_radial(laminate, &loads, &strains, radius, materials, criteria).map_err(core)?;
    let (mut reserve_factor, mut layer_number) = (f64::MAX, 0);
    for layer in &layers {
        for factor in [&layer.rr_lower, &layer.rr_upper] {
            if is_more_critical(factor.minimal_reserve_factor, reserve_factor) {
                reserve_factor = factor.minimal_reserve_factor;
                layer_number = layer.layer_number;
            }
        }
    }
    Ok(TubeSide { loads, strains, layers, reserve_factor, layer_number })
}

fn smaller(tension: &TubeSide, compression: Option<&TubeSide>) -> f64 {
    match compression {
        Some(other) if is_more_critical(other.reserve_factor, tension.reserve_factor) => other.reserve_factor,
        _ => tension.reserve_factor,
    }
}

/// The ABD matrix about the middle of the wall instead of the reference plane
/// of the laminate.
pub(super) fn centred(laminate: &CltLaminate) -> [[f64; 6]; 6] {
    let top = &laminate.layers()[0];
    let offset = top.zm + 0.5 * (top.thickness - laminate.tges());
    let (a, b, d) = (laminate.a_matrix(), laminate.b_matrix(), laminate.d_matrix());
    let mut abd = [[0.0; 6]; 6];
    for i in 0..3 {
        for j in 0..3 {
            abd[i][j] = a[i][j];
            abd[i][j + 3] = b[i][j] - offset * a[i][j];
            abd[i + 3][j] = abd[i][j + 3];
            abd[i + 3][j + 3] = d[i][j] - 2.0 * offset * b[i][j] + offset * offset * a[i][j];
        }
    }
    abd
}

/// D − B·A⁻¹·B, the bending stiffness with free membrane strains.
fn reduced_bending(abd: &[[f64; 6]; 6]) -> Matrix {
    let part = |rows: usize, columns: usize| -> Matrix {
        (0..3).map(|i| (0..3).map(|j| abd[i + rows][j + columns]).collect()).collect()
    };
    let (a, b, mut d) = (part(0, 0), part(0, 3), part(3, 3));
    let bab = mat_mult(&b, &mat_mult(&get_inverse(&a), &b));
    for (row, minus) in d.iter_mut().zip(&bab) {
        row.iter_mut().zip(minus).for_each(|(d, bab)| *d -= bab);
    }
    d
}

/// `flows`: compression by the force and by bending, shear.
fn buckling(
    result: &mut TubeResult,
    abd: &[[f64; 6]; 6],
    length: f64,
    input: &PressureVesselInput,
    [force, bending, shear]: [f64; 3],
) -> Result<(), DetailError> {
    let r = result.mean_radius;
    let tube = TubeBuckling::new(abd, r, length);
    // In an unsymmetric laminate less than D is effective.
    let d = reduced_bending(abd);
    let (ex, ey, exy) = (abd[0][0], abd[1][1], abd[0][1]);
    let phi = (r / (d[0][0] * d[1][1] / (ex * ey)).sqrt().sqrt()).sqrt() / 29.8;
    let gamma_axial = 1.0 - 0.901 * (1.0 - (-phi).exp());
    let gamma_bending = 1.0 - 0.731 * (1.0 - (-phi).exp());
    let mut details = BucklingDetails { phi, gamma_axial, gamma_bending, ..Default::default() };
    // The sum without the couplings.
    let mut simple = 0.0;
    let mut share = |kind: TubeLoad, present: f64, classic: f64, knock_down: f64, allowable: f64, mode: &Mode| {
        result.shares.push(BucklingShare {
            kind,
            present,
            classic,
            knock_down,
            allowable,
            ratio: present / allowable,
            axial_waves: mode.axial,
            circumferential_waves: mode.circumferential,
        });
    };
    if force > 0.0 || bending > 0.0 {
        let mode = tube.critical(Load::Axial)?;
        let uncoupled = tube.uncoupled(Load::Axial);
        details.axial = Some([mode.load, uncoupled.load]);
        details.modes.push(("axial", mode.axial, mode.circumferential));
        details.modes.push(("axial_neglected", uncoupled.axial, uncoupled.circumferential));
        for (kind, present, gamma) in [(TubeLoad::Axial, force, gamma_axial), (TubeLoad::Bending, bending, gamma_bending)] {
            if present > 0.0 {
                share(kind, present, mode.load, gamma, gamma * mode.load, &mode);
                simple += present / (gamma * uncoupled.load);
            }
        }
        if mode.load < 0.95 * uncoupled.load {
            result.notes.push(DetailNote::Coupling { percent: (100.0 * (1.0 - mode.load / uncoupled.load)).round() });
        }
    }
    if shear != 0.0 {
        let mode = tube.critical(if shear > 0.0 { Load::TorsionPositive } else { Load::TorsionNegative })?;
        let c = (ex * ey - exy * exy) / ey;
        let area = 2.0 * PI * r * r;
        let formula = KNOCK_DOWN_TORSION * 21.75 * abd[4][4].powf(0.625) * c.powf(0.375) * r.powf(1.25) / length.sqrt();
        let validity = (abd[4][4] / abd[3][3]).powf(5.0 / 6.0) * (c / (12.0 * abd[3][3])).sqrt() * length * length / r;
        let shell = KNOCK_DOWN_TORSION * mode.load * area;
        let valid = validity >= 500.0;
        let allowable = if valid { formula.min(shell) } else { shell };
        details.torsion = Some(TorsionDetails { validity, allowable: [allowable, shell, formula] });
        details.modes.push(("torsion", mode.axial, mode.circumferential));
        let classic = allowable / area / KNOCK_DOWN_TORSION;
        share(TubeLoad::Torsion, shear.abs(), classic, KNOCK_DOWN_TORSION, allowable / area, &mode);
        simple += if valid { shear.abs() * area / formula } else { f64::NAN };
    }
    let p = input.pressure;
    if p < 0.0 {
        let load = if input.end_caps { Load::Hydrostatic } else { Load::Lateral };
        let mode = tube.critical(load)?;
        let uncoupled = tube.uncoupled(load);
        details.pressure = Some([mode.load, uncoupled.load]);
        details.modes.push(("pressure", mode.axial, mode.circumferential));
        details.modes.push(("pressure_neglected", uncoupled.axial, uncoupled.circumferential));
        share(TubeLoad::Pressure, -p, mode.load, KNOCK_DOWN_PRESSURE, KNOCK_DOWN_PRESSURE * mode.load, &mode);
        simple += -p / (KNOCK_DOWN_PRESSURE * uncoupled.load);
    }
    details.simple = 1.0 / simple;
    let sum: f64 = result.shares.iter().map(|share| share.ratio).sum();
    if !sum.is_finite() {
        return Err(DetailError::NoBuckling);
    }
    result.buckling_reserve_factor = Some(1.0 / sum);
    result.details.buckling = Some(details);
    Ok(())
}
