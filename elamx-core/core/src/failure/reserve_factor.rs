//! Result types for failure criteria.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/{ReserveFactor,Strength}.java

use crate::model::Material;
use serde::{Deserialize, Serialize};

/// Which failure mechanism a reserve factor corresponds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum FailureType {
    Undamaged,
    FiberFailure,
    MatrixFailure,
    /// The criterion does not tell fibre from matrix failure.
    GeneralMaterialFailure,
}

/// The five strengths a criterion may need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    ParTen,
    ParCom,
    NorTen,
    NorCom,
    Shear,
}

impl Strength {
    pub const ALL: &'static [Strength] = &[
        Strength::ParTen,
        Strength::ParCom,
        Strength::NorTen,
        Strength::NorCom,
        Strength::Shear,
    ];

    pub fn of(self, material: &Material) -> f64 {
        match self {
            Strength::ParTen => material.r_par_ten,
            Strength::ParCom => material.r_par_com,
            Strength::NorTen => material.r_nor_ten,
            Strength::NorCom => material.r_nor_com,
            Strength::Shear => material.r_shear,
        }
    }
}

/// What a reader has to know about a reserve factor besides the number. All
/// kinds but `NotIsotropic` mean that there IS no number: the factor is NaN
/// then (`null` in JSON).
///
/// Structured rather than a sentence, so that the interface can say it in the
/// user's language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReserveFactorNote {
    /// These strengths are missing, i.e. not greater than zero.
    MissingStrengths { strengths: Vec<Strength> },
    /// No closed failure surface passes through this equibiaxial strength:
    /// |F12| would reach sqrt(F11 F22).
    InvalidBiaxialStrength { value: f64 },
    /// This parameter has to be greater than zero, or, with `zero_allowed`, at
    /// least zero.
    InvalidParameter { key: String, value: f64, zero_allowed: bool },
    /// With these strengths (and this F12) the failure surface is open: there
    /// are stresses without a reserve factor, or with a negative one.
    OpenSurface,
    /// The shear strength is too large for the compressive one: no kink angle
    /// of the fibres makes the ply fail at its compressive strength.
    NoKinkAngle,
    /// This angle of the fracture plane is not between 0 and 90 degrees.
    InvalidFractureAngle { value: f64 },
    /// Puck's p_spz R_nor_ten / R_shear, which has to be less than 1.
    InvalidSlope { value: f64 },
    /// The criterion's equations have no result for this state, for instance
    /// because the state itself is undefined (singular laminate).
    Undefined,
    /// A yield criterion for metals on a material that is not isotropic. The
    /// factor is computed all the same.
    NotIsotropic,
}

impl std::fmt::Display for ReserveFactorNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReserveFactorNote::MissingStrengths { strengths } => {
                write!(f, "missing strengths (not greater than zero):")?;
                for (i, strength) in strengths.iter().enumerate() {
                    let name = match strength {
                        Strength::ParTen => "R_par_ten",
                        Strength::ParCom => "R_par_com",
                        Strength::NorTen => "R_nor_ten",
                        Strength::NorCom => "R_nor_com",
                        Strength::Shear => "R_shear",
                    };
                    write!(f, "{} {name}", if i == 0 { "" } else { "," })?;
                }
                Ok(())
            }
            ReserveFactorNote::InvalidBiaxialStrength { value } => {
                write!(f, "no closed failure surface passes through the biaxial strength {value}")
            }
            ReserveFactorNote::InvalidParameter { key, value, zero_allowed } => {
                let bound = if *zero_allowed { "must not be negative" } else { "must be greater than 0" };
                write!(f, "{key} = {value} is not admissible, the value {bound}")
            }
            ReserveFactorNote::OpenSurface => {
                write!(f, "the criterion is not applicable for these strengths: the failure body is open")
            }
            ReserveFactorNote::NoKinkAngle => write!(
                f,
                "the criterion is not applicable for these strengths: there is no kink angle of the fibres"
            ),
            ReserveFactorNote::InvalidFractureAngle { value } => {
                write!(f, "alpha_0 = {value} is not admissible, the angle must be between 0 and 90 degrees")
            }
            ReserveFactorNote::InvalidSlope { value } => {
                write!(f, "p_spz R_nor_ten / R_shear = {value} is not possible, the value must be less than 1")
            }
            ReserveFactorNote::Undefined => write!(f, "the criterion is undefined for this state"),
            ReserveFactorNote::NotIsotropic => write!(f, "the material is not isotropic"),
        }
    }
}

/// Result of evaluating a failure criterion at a stress/strain state: the
/// governing reserve factor, which mechanism produced it, and a short name
/// identifying the failure mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ReserveFactor {
    pub failure_name: String,
    /// Infinite where nothing fails, NaN where there is no answer (see `note`).
    /// JSON has neither and carries both as `null`, so read `note` first.
    pub minimal_reserve_factor: f64,
    pub failure_type: FailureType,
    /// Why there is no factor, or what to know about it. Absent as a rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub note: Option<ReserveFactorNote>,
}

impl ReserveFactor {
    /// For a criterion that has to hold at a share of the load only.
    pub fn at_level(mut self, level: f64) -> Self {
        if level != 1.0 {
            self.minimal_reserve_factor /= level;
        }
        self
    }

    /// No load is acting in any of the evaluated directions, so the criterion
    /// cannot govern failure - an infinite reserve.
    pub fn undamaged() -> Self {
        Verdict::UNDAMAGED.into()
    }

    /// No reserve factor can be given, and why.
    pub fn unknown(note: ReserveFactorNote) -> Self {
        ReserveFactor {
            failure_name: String::new(),
            minimal_reserve_factor: f64::NAN,
            failure_type: FailureType::Undamaged,
            note: Some(note),
        }
    }
}

/// A criterion's bare answer: a [`ReserveFactor`] without the heap. The loops
/// that evaluate a criterion a million times work on this one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    pub factor: f64,
    pub mode: &'static str,
    pub failure_type: FailureType,
}

impl Verdict {
    pub const UNDAMAGED: Verdict =
        Verdict { factor: f64::INFINITY, mode: "", failure_type: FailureType::Undamaged };

    pub fn fibre(factor: f64, mode: &'static str) -> Self {
        Verdict { factor, mode, failure_type: FailureType::FiberFailure }
    }

    pub fn matrix(factor: f64, mode: &'static str) -> Self {
        Verdict { factor, mode, failure_type: FailureType::MatrixFailure }
    }

    pub fn general(factor: f64) -> Self {
        Verdict { factor, mode: "Failure", failure_type: FailureType::GeneralMaterialFailure }
    }

    /// The smaller of the two, `self` on a tie.
    pub fn or_smaller(self, other: Verdict) -> Self {
        if other.factor < self.factor {
            other
        } else {
            self
        }
    }
}

impl From<Verdict> for ReserveFactor {
    fn from(verdict: Verdict) -> Self {
        ReserveFactor {
            failure_name: verdict.mode.to_string(),
            minimal_reserve_factor: verdict.factor,
            failure_type: verdict.failure_type,
            note: None,
        }
    }
}
