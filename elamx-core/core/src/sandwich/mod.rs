//! Sandwich panels and bending specimens as a finite element model, with the
//! checks that belong to them: ply failure in the faces, shear and crushing of
//! the core, buckling, wrinkling and dimpling.
//!
//! The finite elements live in a crate of their own, `elamx-sandwich-kernel`,
//! which knows nothing of laminates or failure criteria. This module turns the
//! input into its model and its strains into reserve factors.
//! Reference: eLamX2/Sandwich/src/de/elamx/sandwich/*.java

mod calculate;
mod face;
mod input;
mod model;
mod raw;
mod strength;
#[cfg(test)]
mod tests;

pub use calculate::{calculate, SandwichSolution, Strip};
pub use input::{
    CoreTemplate, EdgeSupport, Range, SandwichInput, SandwichMesh, SandwichRequest, SandwichStructure, SandwichValue, CORE_TEMPLATES, SANDWICH_VALUES,
};
pub use raw::raw_data;

use serde::{Deserialize, Serialize};

/// Which reserve factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum SandwichCheck {
    /// First ply failure in the faces.
    FaceTop,
    FaceBottom,
    /// Shear in the core against its strengths in L and W direction.
    CoreShear,
    /// Tension or compression of the core through the thickness.
    CoreNormal,
    /// Buckling of the whole plate, shear crimping of the core included.
    Buckling,
    /// Wrinkling, from a finite element strip.
    WrinklingTop,
    WrinklingBottom,
    /// Wrinkling after a formula with the usual reduction for initial waviness:
    /// foam after Hoff, honeycomb with a core stiff through the thickness.
    WrinklingFormulaTop,
    WrinklingFormulaBottom,
    /// Buckling of the face over one honeycomb cell.
    DimplingTop,
    DimplingBottom,
}

/// What a reserve factor refers to, for the interface to put into words.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum SandwichDetail {
    /// Nothing to add, or nothing is loaded.
    None,
    /// The ply that fails first, numbered as in the laminate, and how.
    Ply { number: usize, failure: String },
    /// Core shear, mostly in L or in W direction.
    CoreL,
    CoreW,
    Tension,
    Compression,
    /// Direction of the compression, degrees from the x axis.
    Direction { angle: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct SandwichReserve {
    pub check: SandwichCheck,
    /// `None`: nothing there is loaded, so the reserve has no limit.
    pub value: Option<f64>,
    /// Where, if it belongs to a place.
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub detail: SandwichDetail,
}

/// What to know about the results; none of these stops the calculation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum SandwichWarning {
    /// The buckling mode has waves too short for the mesh: the factor is too
    /// high. A finer mesh helps.
    CoarseMesh,
    /// A face was not checked: its material lacks these strengths (names of the
    /// fields of `Material`).
    MissingStrength { check: SandwichCheck, material: String, missing: Vec<String> },
    /// A face was not checked: the criterion cannot use the material's values.
    Criterion { check: SandwichCheck, material: String, message: String },
    /// This check is missing because its calculation found no result.
    NoResult { check: SandwichCheck },
}

/// Why nothing was calculated.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum SandwichError {
    /// A number is outside what makes sense, e.g. a thickness of zero.
    Value { field: String },
    /// Clamp one edge or support at least two.
    Support,
    /// The supports do not fit on the specimen.
    Span,
    /// The loads are too far apart or overlap.
    LoadSpan,
    /// A face laminate has no layers.
    NoLayers,
    /// A layer refers to a material that is not there.
    MissingMaterial { material: String },
    /// The constants of a ply or of the core describe no possible material.
    Material,
    /// The equations have no solution.
    Singular,
    /// No buckling factor was found.
    NotConverged,
    /// More memory than there is or than is reasonable: a coarser mesh.
    Memory,
    /// The numbers left the range a computer can represent.
    Overflow,
    Cancelled,
    /// The request itself could not be read.
    Request { reason: String },
}

impl std::fmt::Display for SandwichError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SandwichError::Value { field } => write!(f, "the value of '{field}' is not possible"),
            SandwichError::Support => write!(f, "the plate is not sufficiently supported: clamp one edge or support at least two"),
            SandwichError::Span => write!(f, "the supports do not fit on the specimen"),
            SandwichError::LoadSpan => write!(f, "the distance of the loads must be smaller than the support span and at least one pad width, or 0"),
            SandwichError::NoLayers => write!(f, "a face laminate has no layers"),
            SandwichError::MissingMaterial { material } => write!(f, "material '{material}' not found"),
            SandwichError::Material => write!(f, "these values do not describe a possible model: check the elastic constants of the materials and of the core"),
            SandwichError::Singular => write!(f, "the equations have no solution: check the supports and stiffnesses"),
            SandwichError::NotConverged => write!(f, "no buckling factor was found"),
            SandwichError::Memory => write!(f, "not enough memory: choose a coarser mesh"),
            SandwichError::Overflow => write!(f, "the values are too far apart to calculate with"),
            SandwichError::Cancelled => write!(f, "cancelled"),
            SandwichError::Request { reason } => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for SandwichError {}

/// The results in numbers; the fields over the plate come beside it as arrays.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct SandwichSummary {
    /// In the order of `SandwichCheck`; only those that belong to the task.
    pub reserves: Vec<SandwichReserve>,
    /// The smallest reserve factor, `None` when nothing is loaded.
    pub critical: Option<SandwichCheck>,
    pub warnings: Vec<SandwichWarning>,
    /// Plate: largest deflection of the middle surface, with its sign. Bending
    /// test: deflection in the middle relative to the supports. Positive in z.
    pub deflection: f64,
    /// Mass per area without adhesive.
    pub area_weight: f64,
    /// Buckling factors on the loads in the plane, the smallest first.
    pub eigenvalues: Vec<f64>,
    /// The buckling factor is not the exact one but one on the safe side: under
    /// loads that hardly press the exact one is very high and hard to find.
    pub buckling_bound: bool,
    /// Lower face, core, upper face.
    pub thickness: [f64; 3],
    /// Unknowns of the finite element model.
    pub unknowns: usize,
    /// |K u - f| / |f|.
    pub residual: f64,
}
