//! Thickness and fibre volume fraction of a ply without voids from the areal
//! weight of its fibres.
//! Reference: eLamX2/Micromechanics/src/de/elamx/micromechanics/PlyThickness.java,
//! after Hexcel, Prepreg Technology, appendix B

use super::{positive, allowed, DetailError, DetailNote};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Above this plies can hardly be made.
const PHI_HIGH: f64 = 0.75;
/// g/m² in t/mm²
const TO_TONS: f64 = 1.0e-12;

/// The densest packing of equal round fibres, π/(2√3).
pub fn phi_max() -> f64 {
    PI / (2.0 * 3.0f64.sqrt())
}

/// What is known beside the areal weight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "given", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum PlyContent {
    /// Share of the resin in the mass, 0 to 1.
    ResinContent { value: f64 },
    /// Share of the fibres in the volume, 0 to 1.
    Phi { value: f64 },
    /// Thickness of the ply in mm.
    Thickness { value: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct PlyThicknessInput {
    /// Mass of the fibres in g/m².
    pub areal_weight: f64,
    pub content: PlyContent,
    /// Densities in t/mm³.
    pub fibre_density: f64,
    pub matrix_density: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct PlyThicknessResult {
    pub resin_content: f64,
    pub phi: f64,
    pub thickness: f64,
    /// Of the ply, in t/mm³.
    pub density: f64,
    pub notes: Vec<DetailNote>,
}

pub fn calculate(input: &PlyThicknessInput) -> Result<PlyThicknessResult, DetailError> {
    let weight = positive("areal_weight", input.areal_weight)?;
    let fibre = positive("fibre_density", input.fibre_density)?;
    let matrix = positive("matrix_density", input.matrix_density)?;
    let fraction = |field: &str, value: f64| allowed(field, value, value > 0.0 && value < 1.0);
    let phi = match input.content {
        PlyContent::ResinContent { value } => {
            let resin = fraction("resin_content", value)?;
            let volume = (1.0 - resin) / fibre;
            volume / (volume + resin / matrix)
        }
        PlyContent::Phi { value } => fraction("phi", value)?,
        PlyContent::Thickness { value } => weight * TO_TONS / (fibre * positive("thickness", value)?),
    };
    // Round fibres cannot lie closer.
    if !(phi > 0.0 && phi < phi_max()) {
        return Err(DetailError::FibreVolume { phi, limit: phi_max() });
    }
    let resin = (1.0 - phi) * matrix;
    let resin_content = match input.content {
        PlyContent::ResinContent { value } => value,
        _ => resin / (resin + phi * fibre),
    };
    let mut notes = Vec::new();
    if phi > PHI_HIGH {
        notes.push(DetailNote::HighFibreVolume { limit: PHI_HIGH });
    }
    notes.push(DetailNote::NoVoids);
    let thickness = weight * TO_TONS / (fibre * phi);
    let density = phi * fibre + (1.0 - phi) * matrix;
    if !(thickness.is_finite() && thickness > 0.0 && density.is_finite()) {
        return Err(DetailError::Magnitude);
    }
    Ok(PlyThicknessResult { resin_content, phi, thickness, density, notes })
}
