//! Draping: how a woven fabric or a unidirectional ply lies on a curved body,
//! how far it shears there and what its flat pattern looks like.
//! Reference: eLamX2/Draping/src/de/elamx/draping/*.java
//!
//! Everything is geometry; no material enters. A fabric is a fishnet: two sets of
//! yarns that cannot stretch, pinned where they cross. A unidirectional ply keeps
//! the distance of its fibres, which slide along each other.

mod body;
mod calculate;
mod net;
mod raw;
mod surface;
#[cfg(test)]
mod tests;

pub use body::{Body, BodyParameter, BODIES};
pub use calculate::drape;
pub use net::{DrapedNet, DrapingCell, DrapingFigures, DrapingQuantity, Triangles, Yarns};
pub use raw::raw_data;
pub use surface::{BodyMesh, Surface};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum Fabric {
    /// Two sets of yarns that cannot stretch, hinged where they cross.
    Woven,
    /// Fibres that cannot stretch and keep their distance but slide along each
    /// other (simple shear).
    Unidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum StartLine {
    /// The yarn stays straight on the surface, as it lies without a sideways pull.
    Geodesic,
    /// Where the plane through the normal at the start point cuts the surface,
    /// like a mark from a laser above.
    Section,
}

/// What is draped, and how.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct DrapingInput {
    pub body: Body,
    /// In the order of the body's parameters, mm and degrees.
    pub dimensions: Vec<f64>,
    /// Start point, -1 to 1 each; (0, 0) is the middle of the body.
    pub start_u: f64,
    pub start_v: f64,
    /// Direction of the warp or the fibres against the reference direction, degrees.
    pub warp_angle: f64,
    /// Between warp and weft, degrees. No meaning for a unidirectional ply.
    pub weave_angle: f64,
    /// Mesh size, mm.
    pub spacing: f64,
    pub fabric: Fabric,
    pub start_line: StartLine,
}

/// Limits of the angle between warp and weft.
pub const MIN_WEAVE_ANGLE: f64 = 30.0;
pub const MAX_WEAVE_ANGLE: f64 = 150.0;
/// Limits of the size of the body over the mesh size.
const MIN_CELLS: f64 = 8.0;
const MAX_CELLS: f64 = 200.0;
/// Where the mesh size starts.
const CELLS: f64 = 60.0;

/// Why nothing was draped: this number is not possible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct DrapingError {
    /// Name of the field of `DrapingInput` or of the dimension.
    pub field: String,
}

impl DrapingError {
    fn new(field: &str) -> Self {
        DrapingError { field: field.to_string() }
    }
}

impl std::fmt::Display for DrapingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the value of '{}' is not possible", self.field)
    }
}

impl std::error::Error for DrapingError {}

/// Smallest and largest sensible mesh size for a body, and the one to start with.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct SpacingRange {
    pub minimum: f64,
    pub maximum: f64,
    pub initial: f64,
}

impl SpacingRange {
    /// Rounded inwards to tenths, so that an input field can hold the limits.
    pub fn of(surface: &Surface) -> SpacingRange {
        let minimum = (10.0 * minimum_spacing(surface)).ceil() / 10.0;
        let maximum = (10.0 * maximum_spacing(surface)).floor() / 10.0;
        let wanted = (2.0 * surface.size() / CELLS).round_ties_even() / 2.0;
        SpacingRange { minimum, maximum, initial: wanted.max(minimum).min(maximum) }
    }
}

fn minimum_spacing(surface: &Surface) -> f64 {
    surface.size() / MAX_CELLS
}

fn maximum_spacing(surface: &Surface) -> f64 {
    (1.5 * minimum_spacing(surface)).max((surface.size() / MIN_CELLS).min(0.5 * surface.smallest_radius()))
}

impl DrapingInput {
    /// Checks everything but the body, which `surface` was made from.
    fn check(&self, surface: &Surface) -> Result<(), DrapingError> {
        let checks = [
            ("start_u", self.start_u.abs() <= 1.0),
            ("start_v", self.start_v.abs() <= 1.0),
            ("warp_angle", self.warp_angle.is_finite()),
            ("weave_angle", (MIN_WEAVE_ANGLE..=MAX_WEAVE_ANGLE).contains(&self.weave_angle)),
            // Some room for rounded values
            ("spacing", (0.99 * minimum_spacing(surface)..=1.01 * maximum_spacing(surface)).contains(&self.spacing)),
        ];
        match checks.iter().find(|(_, good)| !good) {
            Some((field, _)) => Err(DrapingError::new(field)),
            None => Ok(()),
        }
    }
}
