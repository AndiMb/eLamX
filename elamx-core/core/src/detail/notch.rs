//! Strength of a symmetric laminate with a circular hole under a load in x.
//! Reference: eLamX2/.../cutout/{NotchStrength,HoleStress,NotchInput}.java
//!
//! Point and average stress criterion after J. M. Whitney, R. J. Nuismer:
//! *Stress Fracture Criteria for Laminated Composites Containing Stress
//! Concentrations*, J. Compos. Mater. 8 (1974) 253-265 - with the exact stress
//! field instead of their polynomial, which is only right for quasi-isotropic
//! laminates.

use super::{first_ply_factor, positive, positive_if_given, DetailError, DetailNote};
use crate::clt::{CltLaminate, Loads};
use crate::cutout::potential::{Mapping, Potentials};
use crate::cutout::symmetric::force_potentials;
use crate::cutout::{self, CutoutGeometry, CutoutInput};
use crate::failure::CriterionRegistry;
use crate::mathtools::Complex;
use crate::model::Material;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// From here down the width factor is no longer on the safe side.
const MIN_WIDTH_RATIO: f64 = 3.0;
/// Points of the two curves.
const POINTS: usize = 61;
/// How much larger the stress may be elsewhere on the edge before it is worth
/// a note.
const OFF_AXIS: f64 = 1.05;
/// Steps of 0.1 degrees on half the edge; the other half is the same.
const EDGE_POINTS: usize = 1800;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum NotchMethod {
    /// Point stress criterion: the stress at the distance d0 from the edge.
    #[default]
    Psc,
    /// Average stress criterion: its mean from the edge to the distance a0.
    Asc,
}

impl NotchMethod {
    pub const ALL: [NotchMethod; 2] = [NotchMethod::Psc, NotchMethod::Asc];

    /// The name in the project file.
    pub fn code(self) -> &'static str {
        match self {
            NotchMethod::Psc => "psc",
            NotchMethod::Asc => "asc",
        }
    }

    /// The usual distance in mm. Not a material property but a number to be
    /// calibrated with tests.
    pub fn default_distance(self) -> f64 {
        match self {
            NotchMethod::Psc => 1.0,
            NotchMethod::Asc => 3.8,
        }
    }
}

/// What the notched strength needs besides the hole and its load. Part of
/// [`CutoutInput`]; without `strength0` it is not calculated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NotchInput {
    /// Strength of the laminate without hole, in MPa.
    pub strength0: Option<f64>,
    pub method: NotchMethod,
    /// Distance d0 or a0 from the edge, in mm; missing, it is the method's
    /// usual one.
    pub distance: Option<f64>,
    /// Width of the plate, in mm; missing, it is infinite.
    pub width: Option<f64>,
}

impl NotchInput {
    pub fn is_default(&self) -> bool {
        *self == NotchInput::default()
    }

    pub fn distance(&self) -> f64 {
        self.distance.unwrap_or(self.method.default_distance())
    }

    pub(super) fn check(&self) -> Result<(), DetailError> {
        positive_if_given("strength0", self.strength0)?;
        positive_if_given("distance", self.distance)?;
        positive_if_given("width", self.width)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NotchResult {
    /// Stress at the edge of the hole, relative to the one far away.
    pub kt: f64,
    /// The largest stress along the edge as an amount, relative to `kt`, and
    /// where it is, in degrees to the load.
    pub peak_factor: f64,
    pub peak_angle: f64,
    /// Rise of the stress in a plate of finite width.
    pub width_factor: f64,
    /// Strength of the infinitely wide plate with the hole, relative to the one
    /// without.
    pub ratio: f64,
    /// The distance the criterion was used with, in mm.
    pub distance: f64,
    /// Stress far away from the hole at failure, in MPa.
    pub strength: f64,
    /// Stress far away from the hole as it is, in MPa.
    pub stress: f64,
    /// `None` without a load.
    pub reserve_factor: Option<f64>,
    /// `ratio` over the radius of the hole.
    pub radii: Vec<f64>,
    pub ratios: Vec<f64>,
    /// Relative stress over the distance from the edge.
    pub positions: Vec<f64>,
    pub stresses: Vec<f64>,
    pub notes: Vec<DetailNote>,
}

/// Principal root, as `Math.atan2` and half the angle give it.
fn sqrt(z: Complex) -> Complex {
    let (sin, cos) = (0.5 * z.im.atan2(z.re)).sin_cos();
    let r = z.abs().sqrt();
    Complex::new(r * cos, r * sin)
}

/// The stress sigma_x ahead of a circular hole, on the y axis, in an infinite
/// sheet pulled in x with the stress 1. The same field as in [`cutout`], only
/// taken outside the edge: the points z = y s_k belong to points zeta_k outside
/// the unit circle.
pub(super) struct HoleStress(Potentials);

impl HoleStress {
    pub(super) fn new(laminate: &CltLaminate) -> Result<Self, DetailError> {
        // The disturbance is proportional to the load, so 1 N/mm gives it
        // relative to the far field.
        let mapping = Mapping::new(&CutoutGeometry::Circular { a: 1.0 });
        Ok(HoleStress(force_potentials(laminate.a_matrix(), &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0], &mapping)?))
    }

    /// Solves z = (a/zeta + b zeta)/2 for the root with |zeta| >= 1.
    fn zeta(&self, k: usize, ratio: f64) -> Complex {
        let (a, b) = (self.0.a[k], self.0.b[k]);
        let z = self.0.s[k] * ratio;
        let root = sqrt(z * z - a * b);
        let (first, second) = ((z + root) / b, (z - root) / b);
        if first.abs() >= second.abs() {
            first
        } else {
            second
        }
    }

    /// `ratio`: distance from the centre, relative to the radius, at least 1.
    pub(super) fn stress(&self, ratio: f64) -> f64 {
        let p = &self.0;
        let sum: f64 = (0..2)
            .map(|k| {
                let zeta = self.zeta(k, ratio);
                let zeta2 = zeta * zeta;
                let w = (p.b[k] - p.a[k] / zeta2) * 0.5;
                (p.s[k] * p.s[k] * (p.alpha[k] / zeta2 / w)).re
            })
            .sum();
        1.0 + 2.0 * sum
    }

    /// The mean of the stress from the edge to `ratio`, which is larger than 1.
    /// The potential of the stress is known, so the integral is a difference.
    pub(super) fn average(&self, ratio: f64) -> f64 {
        let p = &self.0;
        let sum: f64 = (0..2)
            .map(|k| {
                let difference = Complex::ONE / self.zeta(k, ratio) - Complex::ONE / self.zeta(k, 1.0);
                (p.s[k] * p.alpha[k] * difference).re
            })
            .sum();
        1.0 - 2.0 * sum / (ratio - 1.0)
    }

    fn strength_ratio(&self, method: NotchMethod, radius: f64, distance: f64) -> f64 {
        let end = (radius + distance) / radius;
        let stress = match method {
            NotchMethod::Psc => self.stress(end),
            NotchMethod::Asc => self.average(end),
        };
        // The hole never makes the laminate stronger, even where the stress
        // further away falls below the one outside.
        (1.0 / stress).min(1.0)
    }
}

/// Factor for the width of the plate, after the isotropic sheet.
pub(super) fn width_factor(diameter: f64, width: Option<f64>) -> f64 {
    let Some(width) = width else { return 1.0 };
    let rest = 1.0 - diameter / width;
    (2.0 + rest * rest * rest) / (3.0 * rest)
}

/// Whether the task has a notched strength at all; the diameter if so.
fn check(laminate: &CltLaminate, input: &CutoutInput) -> Result<f64, DetailError> {
    cutout::check_input(laminate, input)?;
    input.notch.check()?;
    let CutoutGeometry::Circular { a: diameter } = input.geometry else {
        return Err(DetailError::NoCircle);
    };
    if !laminate.is_symmetric() {
        return Err(DetailError::Unsymmetric);
    }
    if input.loads()[1..].iter().any(|load| *load != 0.0) {
        return Err(DetailError::NotUniaxial);
    }
    if input.notch.width.is_some_and(|width| width <= diameter) {
        return Err(DetailError::PlateWidth);
    }
    Ok(diameter)
}

fn strength0(input: &CutoutInput) -> Result<f64, DetailError> {
    input.notch.strength0.ok_or_else(|| DetailError::Missing { fields: vec!["strength0".into()] })
}

pub fn calculate(laminate: &CltLaminate, input: &CutoutInput) -> Result<NotchResult, DetailError> {
    let diameter = check(laminate, input)?;
    let strength0 = strength0(input)?;
    let notch = &input.notch;
    let radius = diameter / 2.0;
    let distance = notch.distance();
    let stress = input.n_x / laminate.tges();

    let field = HoleStress::new(laminate)?;
    let kt = field.stress(1.0);
    let width_factor = width_factor(diameter, notch.width);
    let ratio = field.strength_ratio(notch.method, radius, distance);
    let strength = strength0 * ratio / width_factor;
    if !kt.is_finite() || !strength.is_finite() {
        return Err(DetailError::Stiffness);
    }

    let along = |length: f64| (0..POINTS).map(move |i| length * i as f64 / (POINTS - 1) as f64);
    let positions: Vec<f64> = along((2.0 * radius).max(2.0 * distance)).collect();
    let radii: Vec<f64> = along((3.0 * radius).max(5.0 * distance)).collect();
    let stresses = positions.iter().map(|x| field.stress(1.0 + x / radius)).collect();
    let ratios = radii
        .iter()
        .map(|r| if *r == 0.0 { 1.0 } else { field.strength_ratio(notch.method, *r, distance) })
        .collect();

    let (peak_angle, peak) = edge_peak(laminate)?;
    let peak_factor = peak / kt;
    let mut notes = Vec::new();
    if peak_factor > OFF_AXIS {
        notes.push(DetailNote::OffAxisPeak { factor: peak_factor, angle: peak_angle });
    }
    if notch.width.is_some_and(|width| width / diameter < MIN_WIDTH_RATIO) {
        notes.push(DetailNote::NarrowPlate);
    }
    if stress < 0.0 {
        notes.push(DetailNote::CompressionStrength);
    }
    if stress == 0.0 {
        notes.push(DetailNote::NoLoad);
    }
    Ok(NotchResult {
        kt,
        peak_factor,
        peak_angle,
        width_factor,
        ratio,
        distance,
        strength,
        stress,
        reserve_factor: (stress != 0.0).then(|| strength / stress.abs()),
        radii,
        ratios,
        positions,
        stresses,
        notes,
    })
}

/// Where the stress along the edge of the hole is largest, in degrees to the
/// load, and that stress as an amount, relative to the one far away. Plies at
/// an angle to the load move it away from 90 degrees, where the criterion looks,
/// also where others balance them, and it may be a compressive one.
fn edge_peak(laminate: &CltLaminate) -> Result<(f64, f64), DetailError> {
    let unit = CutoutInput {
        n_x: laminate.tges(),
        geometry: CutoutGeometry::Circular { a: 1.0 },
        values: 2 * EDGE_POINTS + 1,
        ..Default::default()
    };
    let edge = cutout::calculate_symmetric(laminate, &unit)?;
    let mut peak = &edge.points[EDGE_POINTS / 2];
    for point in &edge.points[..EDGE_POINTS] {
        // Of two equal peaks rounding must not choose.
        if point.n_theta.abs() > peak.n_theta.abs() * (1.0 + 1e-9) {
            peak = point;
        }
    }
    Ok((peak.alpha, peak.n_theta.abs() / laminate.tges()))
}

/// The distance d0 or a0 that leads to a measured notched strength: the stress
/// far away from the hole at failure, as an amount, in the plate of `input`.
pub fn calibrate_distance(laminate: &CltLaminate, input: &CutoutInput, measured: f64) -> Result<f64, DetailError> {
    let diameter = check(laminate, input)?;
    let strength0 = strength0(input)?;
    positive("measured", measured)?;
    let radius = diameter / 2.0;
    let width_factor = width_factor(diameter, input.notch.width);
    let target = measured * width_factor / strength0;
    let field = HoleStress::new(laminate)?;
    let lowest = 1.0 / field.stress(1.0);
    if !(target > lowest && target < 1.0) {
        return Err(DetailError::NotCalibrated {
            lowest: lowest * strength0 / width_factor,
            highest: strength0 / width_factor,
        });
    }
    let too_small = |distance: f64| field.strength_ratio(input.notch.method, radius, distance) < target;
    let (mut low, mut high) = (0.0, 1.0e-3 * radius);
    while too_small(high) {
        low = high;
        high *= 1.5;
        if high > 1.0e6 * radius {
            return Err(DetailError::NoDistance);
        }
    }
    for _ in 0..100 {
        if !(high - low > 1.0e-14 * high) {
            break;
        }
        let middle = 0.5 * (low + high);
        if too_small(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(high)
}

/// The strength without hole as the stress at which the first ply fails.
pub fn first_ply_failure_stress(
    laminate: &CltLaminate,
    compression: bool,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<f64, DetailError> {
    super::check_laminate(laminate)?;
    let n_x = if compression { -laminate.tges() } else { laminate.tges() };
    let factor = first_ply_factor(laminate, Loads { n_x, ..Default::default() }, materials, criteria)?;
    if factor > 0.0 && factor.is_finite() {
        Ok(factor)
    } else {
        Err(DetailError::NoFailure)
    }
}
