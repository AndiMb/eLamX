//! Shear and peel stress in the adhesive of a lap joint, linear elastic.
//! Reference: eLamX2/Joints/src/de/elamx/joints/Bonded*.java
//!
//! Shear after Volkersen (1938) and Goland/Reissner (1944), the moment factor
//! after L. J. Hart-Smith, *Adhesive-Bonded Single-Lap Joints*, NASA CR-112236
//! (1973); double lap after NASA CR-112235. Other than there, the shear force
//! at the end of the overlap goes into the peel stress as well - without it the
//! peak is about a tenth too low.

use super::{allowed, check_laminate, positive, positive_if_given, DetailError, DetailNote};
use crate::clt::CltLaminate;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Places along the overlap; odd, so that one is in the middle.
const POINTS: usize = 121;
/// From this thickness on a part may fail in peel itself, in mm.
const THICK: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum LapType {
    /// Two equal parts.
    Single,
    /// This laminate in the middle, the second one on both sides.
    Double,
}

impl LapType {
    pub const ALL: [LapType; 2] = [LapType::Single, LapType::Double];

    /// The name in the project file.
    pub fn code(self) -> &'static str {
        match self {
            LapType::Single => "single",
            LapType::Double => "double",
        }
    }
}

/// Lengths in mm, stresses in MPa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BondedJointInput {
    pub joint_type: LapType,
    /// N/mm, tension positive.
    pub load: Option<f64>,
    pub overlap: f64,
    pub bond_thickness: f64,
    /// Only the single lap needs it.
    pub adhesive_e: Option<f64>,
    pub adhesive_g: Option<f64>,
    pub allow_shear: Option<f64>,
    pub allow_peel: Option<f64>,
    /// UUID of the laminate of each outer part, `None` for the same one; only
    /// used by the double lap.
    pub partner: Option<String>,
}

impl Default for BondedJointInput {
    fn default() -> Self {
        BondedJointInput {
            joint_type: LapType::Single,
            load: None,
            overlap: 25.0,
            bond_thickness: 0.2,
            adhesive_e: None,
            adhesive_g: None,
            allow_shear: None,
            allow_peel: None,
            partner: None,
        }
    }
}

impl BondedJointInput {
    /// The laminate of the outer parts, if it is needed and another one.
    pub fn partner_uuid(&self) -> Option<&str> {
        self.partner.as_deref().filter(|_| self.joint_type == LapType::Double)
    }

    /// The first value that is not admissible by itself.
    pub fn check_values(&self) -> Result<(), DetailError> {
        if let Some(load) = self.load {
            allowed("load", load, true)?;
        }
        positive("overlap", self.overlap)?;
        allowed("bond_thickness", self.bond_thickness, (0.01..=5.0).contains(&self.bond_thickness))?;
        positive_if_given("adhesive_e", self.adhesive_e)?;
        positive_if_given("adhesive_g", self.adhesive_g)?;
        positive_if_given("allow_shear", self.allow_shear)?;
        positive_if_given("allow_peel", self.allow_peel)?;
        Ok(())
    }

    /// Load, E and G; E is NaN where the double lap goes without.
    fn check(&self) -> Result<[f64; 3], DetailError> {
        self.check_values()?;
        let load = self.load.filter(|load| *load != 0.0).ok_or(DetailError::NoLoad)?;
        if load < 0.0 {
            return Err(DetailError::Compression);
        }
        let mut missing = Vec::new();
        if self.adhesive_e.is_none() && self.joint_type == LapType::Single {
            missing.push("adhesive_e".to_string());
        }
        if self.adhesive_g.is_none() {
            missing.push("adhesive_g".to_string());
        }
        match self.adhesive_g {
            Some(g) if missing.is_empty() => Ok([load, self.adhesive_e.unwrap_or(f64::NAN), g]),
            _ => Err(DetailError::Missing { fields: missing }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BondedJointResult {
    /// From -L/2 to L/2, closer at the ends. In a double lap the middle part is
    /// loaded at the left end.
    pub positions: Vec<f64>,
    pub shear: Vec<f64>,
    /// `None` for the double lap, where it is not calculated.
    pub peel: Option<Vec<f64>>,
    /// Moment at the end of the overlap relative to P (t + eta)/2; single lap.
    pub moment_factor: Option<f64>,
    pub mean_shear: f64,
    pub max_shear: f64,
    /// Largest tension across the adhesive.
    pub max_peel: Option<f64>,
    /// `None` without the strength.
    pub shear_reserve: Option<f64>,
    /// `None` without the strength or the peel stress.
    pub peel_reserve: Option<f64>,
    pub notes: Vec<DetailNote>,
    #[serde(skip)]
    pub(super) steps: Steps,
}

impl BondedJointResult {
    pub fn minimal_reserve_factor(&self) -> Option<f64> {
        [self.shear_reserve, self.peel_reserve].into_iter().flatten().reduce(f64::min)
    }
}

/// What the raw data show on the way.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Steps {
    Single { a11: f64, d11: f64, e: f64, xi: f64, m0: f64, v: f64, beta: f64, chi: f64 },
    /// One outer part and half of the middle one.
    Double { stiffness: [f64; 2], beta: f64 },
}

/// cosh(x)/cosh(end) for |x| <= end, without overflow.
fn cosh_by_cosh(x: f64, end: f64) -> f64 {
    ((x - end).exp() + (-x - end).exp()) / (1.0 + (-2.0 * end).exp())
}

fn sinh_by_cosh(x: f64, end: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    (x.abs() - end).exp() * -(-2.0 * x.abs()).exp_m1() / (1.0 + (-2.0 * end).exp()) * x.signum()
}

fn cosh_by_sinh(x: f64, end: f64) -> f64 {
    ((x - end).exp() + (-x - end).exp()) / -(-2.0 * end).exp_m1()
}

/// Closer at the ends, where the peaks are, both of them exactly.
fn places(overlap: f64) -> Vec<f64> {
    (0..POINTS)
        .map(|i| match i {
            _ if i == POINTS - 1 => 0.5 * overlap,
            _ if i == POINTS / 2 => 0.0,
            _ => -0.5 * overlap * (PI * i as f64 / (POINTS - 1) as f64).cos(),
        })
        .collect()
}

/// `laminate` is this part, its x along the load; `partner` the laminate of the
/// outer parts of a double lap, `None` for the same one.
pub fn calculate(laminate: &CltLaminate, partner: Option<&CltLaminate>, input: &BondedJointInput) -> Result<BondedJointResult, DetailError> {
    check_laminate(laminate)?;
    let [load, e, g] = input.check()?;
    let result = match input.joint_type {
        LapType::Single if !laminate.is_symmetric() => return Err(DetailError::Unsymmetric),
        LapType::Single => single(laminate, input, load, e, g),
        LapType::Double => {
            let partner = match (partner, &input.partner) {
                (Some(partner), _) => partner,
                (None, None) => laminate,
                (None, Some(uuid)) => return Err(DetailError::MissingLaminate { uuid: uuid.clone() }),
            };
            check_laminate(partner)?;
            double(laminate, partner, input, load / 2.0, g)
        }
    };
    if !result.max_shear.is_finite() || result.max_peel.is_some_and(|p| !p.is_finite()) {
        return Err(DetailError::Stiffness);
    }
    Ok(result)
}

fn largest_amount(values: &[f64]) -> f64 {
    values.iter().fold(0.0, |max, v| if v.is_nan() { f64::NAN } else { v.abs().max(max) })
}

fn single(laminate: &CltLaminate, input: &BondedJointInput, p: f64, ea: f64, g: f64) -> BondedJointResult {
    let (length, eta) = (input.overlap, input.bond_thickness);
    let t = laminate.tges();
    let d = laminate.d_matrix()[0][0];
    let a11 = laminate.abd_inv_matrix()[0][0];
    let c = length / 2.0;
    let e = (t + eta) / 2.0;
    let xi = (p / d).sqrt();
    let k = 1.0 / (1.0 + xi * c + xi * c * xi * c / 6.0);
    let m0 = k * p * e;
    let v = (2.0 * p * e - 2.0 * m0) / length;

    let beta = (g / eta * (2.0 * a11 + 2.0 * e * e / d)).sqrt();
    // Slope of the shear stress at the end:
    // tau = slope/beta cosh(beta s)/sinh(beta c) + constant
    let slope = g / eta * (a11 * p + e * m0 / d);
    let constant = (p - 2.0 * slope / (beta * beta)) / length;

    let chi = (ea / (2.0 * eta * d)).powf(0.25);
    let x = chi * c;
    let (sin, cos) = x.sin_cos();
    let tanh = x.tanh();
    // Coefficients times cosh(x), so that long joints do not overflow. The two
    // rows are the shear force and the moment at the end.
    let r1 = v * chi;
    let r2 = ea * m0 / (eta * d) / (2.0 * chi * chi);
    let (m11, m12) = (sin + cos * tanh, sin - cos * tanh);
    let (m21, m22) = (-sin * tanh, cos);
    let det = m11 * m22 - m12 * m21;
    let a = (r1 * m22 - m12 * r2) / det;
    let b = (m11 * r2 - m21 * r1) / det;

    let positions = places(length);
    let shear: Vec<f64> = positions.iter().map(|s| slope / beta * cosh_by_sinh(beta * s, beta * c) + constant).collect();
    let peel: Vec<f64> = positions
        .iter()
        .map(|s| {
            let (sin, cos) = (chi * s).sin_cos();
            a * cos * cosh_by_cosh(chi * s, x) + b * sin * sinh_by_cosh(chi * s, x)
        })
        .collect();
    let mut notes = vec![DetailNote::Elastic];
    if t > THICK {
        notes.push(DetailNote::ThickPart);
    }
    finish(input, positions, shear, Some(peel), Some(k), p / length, notes, Steps::Single { a11, d11: d, e, xi, m0, v, beta, chi })
}

/// Half a model: one outer part and half of the middle one, with half the load.
fn double(laminate: &CltLaminate, partner: &CltLaminate, input: &BondedJointInput, p: f64, g: f64) -> BondedJointResult {
    let length = input.overlap;
    let s1 = 1.0 / partner.abd_inv_matrix()[0][0];
    let s2 = 0.5 / laminate.abd_inv_matrix()[0][0];
    let beta = (g / input.bond_thickness * (1.0 / s1 + 1.0 / s2)).sqrt();
    let x = beta * length / 2.0;
    let imbalance = (s1 - s2) / (s1 + s2);
    let positions = places(length);
    let shear = positions
        .iter()
        .map(|s| p * beta / 2.0 * (cosh_by_sinh(beta * s, x) - imbalance * sinh_by_cosh(beta * s, x)))
        .collect();
    let mut notes = vec![DetailNote::Elastic, DetailNote::NoPeel];
    if !laminate.is_symmetric() || !partner.is_symmetric() {
        notes.push(DetailNote::Unsymmetric);
    }
    if laminate.tges() > THICK || partner.tges() > THICK {
        notes.push(DetailNote::ThickPart);
    }
    finish(input, positions, shear, None, None, p / length, notes, Steps::Double { stiffness: [s1, s2], beta })
}

#[allow(clippy::too_many_arguments)]
fn finish(
    input: &BondedJointInput,
    positions: Vec<f64>,
    shear: Vec<f64>,
    peel: Option<Vec<f64>>,
    moment_factor: Option<f64>,
    mean_shear: f64,
    mut notes: Vec<DetailNote>,
    steps: Steps,
) -> BondedJointResult {
    let max_shear = largest_amount(&shear);
    let max_peel = peel.as_ref().map(|peel| peel.iter().fold(0.0f64, |max, p| if p.is_nan() { f64::NAN } else { p.max(max) }));
    let mut missing = Vec::new();
    if input.allow_shear.is_none() {
        missing.push("allow_shear".to_string());
    }
    if input.allow_peel.is_none() && peel.is_some() {
        missing.push("allow_peel".to_string());
    }
    if !missing.is_empty() {
        notes.insert(0, DetailNote::Missing { fields: missing });
    }
    BondedJointResult {
        positions,
        shear,
        peel,
        moment_factor,
        mean_shear,
        max_shear,
        max_peel,
        shear_reserve: input.allow_shear.map(|allowable| allowable / max_shear),
        peel_reserve: input.allow_peel.zip(max_peel).map(|(allowable, peel)| allowable / peel),
        notes,
        steps,
    }
}
