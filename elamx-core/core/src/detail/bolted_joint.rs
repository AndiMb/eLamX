//! A row of bolts behind each other: load distribution from a chain of
//! springs, checks of this laminate and of the bolt.
//! Reference: eLamX2/Joints/src/de/elamx/joints/Bolted*.java
//!
//! Stress concentrations after L. J. Hart-Smith, *Bolted Joints in
//! Graphite-Epoxy Composites*, NASA CR-144899 (1976), eq. (1), (2), (8), (26)
//! and (29); flexibility of the bolts after H. Huth, ASTM STP 927 (1986).
//!
//! The second part is only a spring here. Nothing checks it, and bending of a
//! joint in single shear, clamping force and friction are left out.

use super::{allowed, check_laminate, positive, positive_if_given, DetailError, DetailNote};
use crate::clt::CltLaminate;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const MAX_BOLTS: usize = 10;

/// Coefficients of the bolts' flexibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum Fastener {
    CompositeBolted,
    MetalBolted,
    MetalRiveted,
}

impl Fastener {
    pub const ALL: [Fastener; 3] = [Fastener::CompositeBolted, Fastener::MetalBolted, Fastener::MetalRiveted];

    /// The name in the project file.
    pub fn code(self) -> &'static str {
        match self {
            Fastener::CompositeBolted => "composite_bolted",
            Fastener::MetalBolted => "metal_bolted",
            Fastener::MetalRiveted => "metal_riveted",
        }
    }

    /// Exponent a and factor b.
    pub(super) fn coefficients(self) -> [f64; 2] {
        match self {
            Fastener::CompositeBolted => [2.0 / 3.0, 4.2],
            Fastener::MetalBolted => [2.0 / 3.0, 3.0],
            Fastener::MetalRiveted => [2.0 / 5.0, 2.2],
        }
    }
}

/// The part this laminate is bolted to. In double shear it lies on both sides,
/// and this describes one of the two.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum BoltedPartner {
    /// The same laminate again.
    Same,
    /// Another laminate of the project.
    Laminate { uuid: String },
    /// A plate of this Young's modulus and thickness.
    Plate { e: f64, t: f64 },
}

/// eLamX's plate, where the file gives only one of its two values.
pub const DEFAULT_PLATE: (f64, f64) = (70_000.0, 2.0);

/// Lengths in mm, forces in N, stresses in MPa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BoltedJointInput {
    /// Load of one pitch width, tension positive.
    pub load: Option<f64>,
    pub diameter: f64,
    /// Pitch across the load.
    pub pitch_width: f64,
    pub edge_distance: f64,
    /// Pitch along the load.
    pub pitch_length: f64,
    pub partner: BoltedPartner,
    pub bolt_e: f64,
    pub allow_bolt_shear: Option<f64>,
    /// Tensile strength of the laminate without hole.
    pub allow_tension: Option<f64>,
    pub allow_bearing: Option<f64>,
    pub allow_shearout: Option<f64>,
    /// What is left of the elastic stress concentration at failure: 0 nothing,
    /// 1 all of it.
    pub relief_c: f64,
    /// Behind each other, 1 to [`MAX_BOLTS`].
    pub bolts: usize,
    /// 1 or 2
    pub shear_planes: usize,
    pub fastener: Fastener,
}

impl Default for BoltedJointInput {
    fn default() -> Self {
        BoltedJointInput {
            load: None,
            diameter: 6.0,
            pitch_width: 30.0,
            edge_distance: 18.0,
            pitch_length: 24.0,
            partner: BoltedPartner::Same,
            bolt_e: 110_000.0,
            allow_bolt_shear: None,
            allow_tension: None,
            allow_bearing: None,
            allow_shearout: None,
            relief_c: 0.27,
            bolts: 1,
            shear_planes: 1,
            fastener: Fastener::CompositeBolted,
        }
    }
}

impl BoltedJointInput {
    /// The laminate of the second part, if it is another one.
    pub fn partner_uuid(&self) -> Option<&str> {
        match &self.partner {
            BoltedPartner::Laminate { uuid } => Some(uuid),
            _ => None,
        }
    }

    /// The first value that is not admissible by itself.
    pub fn check_values(&self) -> Result<(), DetailError> {
        if let Some(load) = self.load {
            allowed("load", load, true)?;
        }
        positive("diameter", self.diameter)?;
        positive("pitch_width", self.pitch_width)?;
        positive("edge_distance", self.edge_distance)?;
        positive("pitch_length", self.pitch_length)?;
        if let BoltedPartner::Plate { e, t } = self.partner {
            positive("partner_e", e)?;
            positive("partner_t", t)?;
        }
        positive("bolt_e", self.bolt_e)?;
        for check in BoltCheck::ALL {
            positive_if_given(check.field(), check.allowable(self))?;
        }
        allowed("relief_c", self.relief_c, (0.0..=1.0).contains(&self.relief_c))?;
        allowed("bolts", self.bolts as f64, (1..=MAX_BOLTS).contains(&self.bolts))?;
        allowed("shear_planes", self.shear_planes as f64, (1..=2).contains(&self.shear_planes))?;
        Ok(())
    }

    /// The load, once everything fits together.
    fn check(&self) -> Result<f64, DetailError> {
        self.check_values()?;
        let load = self.load.filter(|load| *load != 0.0).ok_or(DetailError::NoLoad)?;
        if self.pitch_width <= self.diameter {
            return Err(DetailError::PitchWidth);
        }
        if self.edge_distance < self.diameter {
            return Err(DetailError::EdgeDistance);
        }
        if self.bolts > 1 && self.pitch_length < 2.0 * self.diameter {
            return Err(DetailError::PitchLength);
        }
        if theta(self.edge_distance / self.pitch_width) < 0.0 {
            return Err(DetailError::EdgeByWidth);
        }
        Ok(load)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum BoltCheck {
    NetTension,
    Bearing,
    Shearout,
    BoltShear,
}

impl BoltCheck {
    pub const ALL: [BoltCheck; 4] = [BoltCheck::NetTension, BoltCheck::Bearing, BoltCheck::Shearout, BoltCheck::BoltShear];

    pub fn code(self) -> &'static str {
        match self {
            BoltCheck::NetTension => "net_tension",
            BoltCheck::Bearing => "bearing",
            BoltCheck::Shearout => "shearout",
            BoltCheck::BoltShear => "bolt_shear",
        }
    }

    /// The input with the strength this check needs.
    pub fn field(self) -> &'static str {
        match self {
            BoltCheck::NetTension => "allow_tension",
            BoltCheck::Bearing => "allow_bearing",
            BoltCheck::Shearout => "allow_shearout",
            BoltCheck::BoltShear => "allow_bolt_shear",
        }
    }

    fn allowable(self, input: &BoltedJointInput) -> Option<f64> {
        match self {
            BoltCheck::NetTension => input.allow_tension,
            BoltCheck::Bearing => input.allow_bearing,
            BoltCheck::Shearout => input.allow_shearout,
            BoltCheck::BoltShear => input.allow_bolt_shear,
        }
    }

    fn holds_under_compression(self) -> bool {
        matches!(self, BoltCheck::Bearing | BoltCheck::BoltShear)
    }
}

/// One check at every bolt.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BoltCheckResult {
    pub check: BoltCheck,
    /// In MPa.
    pub stresses: Vec<f64>,
    /// `None` without the strength.
    pub reserve_factors: Option<Vec<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CriticalBolt {
    pub check: BoltCheck,
    /// Counted from 1.
    pub bolt: usize,
    pub reserve_factor: f64,
}

/// Bolt 1 is at the loaded end of this laminate, the last one at its free edge.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BoltedJointResult {
    /// Load of each bolt, signed as the load.
    pub loads: Vec<f64>,
    /// What passes each bolt in this laminate.
    pub bypass: Vec<f64>,
    /// Only the checks that hold for the direction of the load.
    pub checks: Vec<BoltCheckResult>,
    /// The smallest reserve factor; `None` without any strength.
    pub critical: Option<CriticalBolt>,
    pub notes: Vec<DetailNote>,
    #[serde(skip)]
    pub(super) steps: Steps,
}

/// What the raw data show on the way.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Steps {
    pub ex: [f64; 2],
    pub thickness: [f64; 2],
    pub flexibility: f64,
    pub plate_stiffness: [f64; 2],
    pub kte_loaded: f64,
    pub kte_open: f64,
    pub ktc: [f64; 2],
}

/// Influence of the edge distance on the loaded hole, eq. (2).
pub(super) fn theta(edge_by_width: f64) -> f64 {
    if edge_by_width >= 1.0 {
        1.0
    } else {
        1.5 - 0.5 / edge_by_width
    }
}

/// Elastic stress concentration at the loaded hole, relative to the net
/// section, eq. (1). `w` is the width by the diameter.
pub(super) fn loaded_hole_factor(w: f64, edge_by_width: f64) -> f64 {
    2.0 + (w - 1.0) - 1.5 * (w - 1.0) / (w + 1.0) * theta(edge_by_width)
}

/// The same at a hole that carries no load, eq. (8).
pub(super) fn open_hole_factor(w: f64) -> f64 {
    2.0 + (1.0 - 1.0 / w).powi(3)
}

/// Flexibility of a bolt in mm/N. In double shear part 1 is the middle one.
pub(super) fn flexibility(fastener: Fastener, shear_planes: usize, d: f64, bolt_e: f64, [t1, t2]: [f64; 2], [e1, e2]: [f64; 2]) -> f64 {
    let [a, b] = fastener.coefficients();
    let n = shear_planes as f64;
    ((t1 + t2) / (2.0 * d)).powf(a) * b / n
        * (1.0 / (t1 * e1) + 1.0 / (n * t2 * e2) + 1.0 / (2.0 * t1 * bolt_e) + 1.0 / (2.0 * n * t2 * bolt_e))
}

/// The load of each bolt. `k1` and `k2` are the stiffnesses of the loaded and
/// of the other part between two bolts, `bolt` that of a bolt.
pub(super) fn distribute(bolts: usize, k1: f64, k2: f64, bolt: f64, load: f64) -> Vec<f64> {
    // Behind bolt i the loaded part carries P - S and the other one S, with
    // S = F1 + ... + Fi. The displacements fit if
    // (F[i+1] - F[i])/bolt = S/k2 - (P - S)/k1. Unknown are the sums S: a
    // tridiagonal, diagonally dominant system, scaled by the bolt so that very
    // stiff ones can be calculated too.
    let n = bolts - 1;
    let mut sums = vec![0.0; bolts + 1];
    sums[bolts] = load;
    let coupling = bolt / k1 + bolt / k2;
    let mut factor = vec![0.0; n + 1];
    let mut rhs = vec![0.0; n + 1];
    for i in 1..=n {
        let diagonal = 2.0 + coupling - factor[i - 1];
        factor[i] = 1.0 / diagonal;
        rhs[i] = (bolt / k1 * load + rhs[i - 1] + if i == n { load } else { 0.0 }) / diagonal;
    }
    for i in (1..=n).rev() {
        sums[i] = rhs[i] + if i == n { 0.0 } else { factor[i] * sums[i + 1] };
    }
    sums.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// `laminate` is this part, its x along the load. `partner` is the laminate of
/// the second part, `None` where the input describes a plate.
pub fn calculate(laminate: &CltLaminate, partner: Option<&CltLaminate>, input: &BoltedJointInput) -> Result<BoltedJointResult, DetailError> {
    check_laminate(laminate)?;
    let load = input.check()?;
    let (d, w, e) = (input.diameter, input.pitch_width, input.edge_distance);
    let c = input.relief_c;
    let (e2, t2) = match (&input.partner, partner) {
        (BoltedPartner::Plate { e, t }, _) => (*e, *t),
        (_, Some(partner)) => {
            check_laminate(partner)?;
            (partner.ex_simple(), partner.tges())
        }
        (BoltedPartner::Same, None) => (laminate.ex_simple(), laminate.tges()),
        (BoltedPartner::Laminate { uuid }, None) => return Err(DetailError::MissingLaminate { uuid: uuid.clone() }),
    };
    let ex = [laminate.ex_simple(), e2];
    let thickness = [laminate.tges(), t2];
    let t1 = thickness[0];
    let planes = input.shear_planes as f64;

    let flexibility = flexibility(input.fastener, input.shear_planes, d, input.bolt_e, thickness, ex);
    let plate_stiffness = [ex[0] * t1 * w / input.pitch_length, planes * e2 * t2 * w / input.pitch_length];
    let loads = distribute(input.bolts, plate_stiffness[0], plate_stiffness[1], 1.0 / flexibility, load);
    if loads.iter().any(|value| !value.is_finite()) {
        return Err(DetailError::Stiffness);
    }
    let mut rest = load;
    let mut bypass: Vec<f64> = loads
        .iter()
        .map(|value| {
            rest -= value;
            rest
        })
        .collect();
    // Nothing is left behind the last bolt; the difference would leave noise.
    bypass[input.bolts - 1] = 0.0;

    let tension = load > 0.0;
    let kte_loaded = loaded_hole_factor(w / d, e / w);
    let kte_open = open_hole_factor(w / d);
    let ktc = [1.0 + c * (kte_loaded - 1.0), 1.0 + c * (kte_open - 1.0)];
    let mut critical: Option<CriticalBolt> = None;
    let mut missing = Vec::new();
    let mut checks = Vec::new();
    for check in BoltCheck::ALL {
        if !tension && !check.holds_under_compression() {
            continue;
        }
        let stresses: Vec<f64> = loads
            .iter()
            .zip(&bypass)
            .map(|(load, bypass)| {
                let p = load.abs();
                match check {
                    BoltCheck::NetTension => (ktc[0] * p + ktc[1] * bypass.abs()) / (t1 * (w - d)),
                    BoltCheck::Bearing => p / (d * t1),
                    BoltCheck::Shearout => p / (2.0 * e * t1),
                    BoltCheck::BoltShear => p / (planes * PI * d * d / 4.0),
                }
            })
            .collect();
        let reserve_factors = check.allowable(input).map(|allowable| stresses.iter().map(|s| allowable / s).collect::<Vec<f64>>());
        match &reserve_factors {
            None => missing.push(check.field().to_string()),
            Some(factors) => {
                for (i, factor) in factors.iter().enumerate() {
                    if critical.is_none_or(|c| *factor < c.reserve_factor) {
                        critical = Some(CriticalBolt { check, bolt: i + 1, reserve_factor: *factor });
                    }
                }
            }
        }
        checks.push(BoltCheckResult { check, stresses, reserve_factors });
    }

    let mut notes = Vec::new();
    if !missing.is_empty() {
        notes.push(DetailNote::Missing { fields: missing });
    }
    if !tension {
        notes.push(DetailNote::CompressionChecks);
    }
    add_warnings(&mut notes, laminate, input);
    // With every result: its smallest reserve factor is not the one of the
    // whole joint.
    notes.push(match (&input.partner, input.shear_planes) {
        (BoltedPartner::Plate { .. }, _) => DetailNote::ScopePlate,
        (_, 1) => DetailNote::ScopeSingle,
        _ => DetailNote::ScopeDouble,
    });
    Ok(BoltedJointResult {
        loads,
        bypass,
        checks,
        critical,
        notes,
        steps: Steps { ex, thickness, flexibility, plate_stiffness, kte_loaded, kte_open, ktc },
    })
}

fn add_warnings(notes: &mut Vec<DetailNote>, laminate: &CltLaminate, input: &BoltedJointInput) {
    let (d, t) = (input.diameter, laminate.tges());
    if input.edge_distance < 3.0 * d {
        notes.push(DetailNote::SmallEdgeDistance);
    }
    if input.pitch_width < 4.0 * d {
        notes.push(DetailNote::SmallPitchWidth);
    }
    if d < t || d > 3.0 * t {
        notes.push(DetailNote::DiameterByThickness);
    }
    // Ply angles repeat after 180 degrees.
    let diagonal: f64 = laminate
        .layers()
        .iter()
        .filter(|layer| (layer.angle_deg.rem_euclid(90.0) - 45.0).abs() < 0.5)
        .map(|layer| layer.thickness)
        .sum();
    if diagonal < 0.4 * t * (1.0 - 1.0e-9) {
        notes.push(DetailNote::FewDiagonalPlies);
    }
    if !laminate.is_symmetric() {
        notes.push(DetailNote::Unsymmetric);
    }
}
