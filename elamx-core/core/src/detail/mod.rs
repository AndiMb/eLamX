//! Checks beside the classical ones: the open hole's strength, bolted and
//! bonded joints, thin-walled profiles, shear between the plies, unfolding of
//! corners, and the strength of all load cases.
//! Reference: eLamX2/Joints, eLamX2/Profile and Notch*.java in
//! eLamX2/Classical_Laminated_Plate_Theory_Cutout
//!
//! None of them discretises anything: each is a closed formula, a short linear
//! system or a small eigenvalue problem around the laminate's own stiffnesses.
//! What they have in common stands here - the reasons why nothing is
//! calculated, the notes on what a result does not cover, and the reserve
//! factor of a loaded laminate. Both are codes, for the interface to put into
//! words.
//!
//! A value that is not given is `None`, never 0: without a strength there is no
//! reserve factor but a note naming what is missing.

pub mod bolted_joint;
pub mod bonded_joint;
pub mod corner;
pub mod coupon;
pub mod interlaminar;
mod local_buckling;
pub mod notch;
pub mod ply_thickness;
pub mod profile;
pub(crate) mod raw;
pub mod requests;
pub mod strength;
pub mod tube;
mod tube_buckling;
#[cfg(test)]
mod coupon_tests;
#[cfg(test)]
mod strength_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tube_tests;

use crate::clt::{determine_values, get_layer_results, CltLaminate, Loads, Strains};
use crate::cutout::CutoutError;
use crate::failure::CriterionRegistry;
use crate::model::Material;
use serde::Serialize;
use std::collections::HashMap;

/// Why nothing was calculated.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum DetailError {
    /// The request itself could not be read.
    Request { reason: String },
    /// The laminate or the hole cannot be calculated with. `message` is the
    /// core's own, the one the other calculations give for the same reason.
    Core { message: String },
    /// This input is outside what makes sense, e.g. a length of zero.
    Value { field: String },
    /// The calculation needs these inputs.
    Missing { fields: Vec<String> },
    /// The second laminate is not in the project.
    MissingLaminate { uuid: String },
    /// This property of a material is missing.
    MissingProperty { property: MaterialProperty },
    /// Only defined for symmetric laminates.
    Unsymmetric,
    /// The loads or strains are not finite or too large.
    Loads,
    /// The result is not in equilibrium, so it cannot be used.
    Equilibrium,
    /// The equations have no usable solution; the stiffnesses are too far apart.
    Stiffness,

    /// Notched strength: only for circular holes.
    NoCircle,
    /// Notched strength: only for a load n_x.
    NotUniaxial,
    /// The plate is not wider than the hole.
    PlateWidth,
    /// The measured strength has to lie between these, in MPa.
    NotCalibrated { lowest: f64, highest: f64 },
    /// No distance leads to the measured strength.
    NoDistance,
    /// No first ply failure: a strength is missing or nothing fails.
    NoFailure,

    /// No load, or one of zero.
    NoLoad,
    /// The pitch across the load is not larger than the diameter.
    PitchWidth,
    /// The edge distance is smaller than the diameter.
    EdgeDistance,
    /// The pitch along the load is smaller than two diameters.
    PitchLength,
    /// The edge distance is smaller than a third of the pitch across the load;
    /// the stress concentration formula does not apply there.
    EdgeByWidth,

    /// Bonded joint under compression: its stability decides, which is not
    /// calculated.
    Compression,
    /// The stiffener would lie outside the plate; its position may be up to
    /// this far from the centre, in mm.
    OutsidePlate { limit: f64 },
    /// The inner radius of a corner has to be positive: the radius is that of
    /// the mid-plane and has to be larger than half the thickness, `smallest`.
    InnerRadius { smallest: f64 },
    /// The inner radius of a tube, its mean radius less half the wall, has to
    /// be greater than zero.
    TubeRadius,
    /// The buckling load cannot be calculated.
    NoBuckling,
    /// Tests: this is not an unambiguous number.
    NotANumber { text: String },
    /// Tests: the point or comma in this can be a decimal sign or separate
    /// thousands, and no other value of the list tells which.
    Ambiguous { text: String },
    /// Tests: this value is not greater than zero.
    NotPositive { text: String },
    /// The values are too large or too small to calculate with.
    Magnitude,
    /// Tests: fewer values than `minimum`.
    TooFew { minimum: usize },
    /// Values in this unit cannot be taken over.
    Unit { unit: String },
    /// Without scatter there is no A- or B-basis.
    NoBasis,
    /// The A- or B-basis is not positive.
    BasisNotPositive,
    /// Round fibres cannot take up so much of the volume.
    FibreVolume { phi: f64, limit: f64 },
}

impl std::fmt::Display for DetailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // For logs and tests; the interface has a text for each code.
        f.write_str(&serde_json::to_string(self).unwrap_or_default())
    }
}

impl std::error::Error for DetailError {}

impl From<CutoutError> for DetailError {
    fn from(error: CutoutError) -> Self {
        core(error)
    }
}

pub(crate) fn core(error: impl std::fmt::Display) -> DetailError {
    DetailError::Core { message: error.to_string() }
}

/// A property of a material, `material` by its name.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct MaterialProperty {
    /// Field of `Material` or, for `r13`, `r23` and `r33t`, the strength
    /// between the plies.
    pub property: String,
    pub material: String,
}

/// What to know about a result; none of these stops the calculation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum DetailNote {
    /// These inputs are not given, so the checks that need them are missing.
    Missing { fields: Vec<String> },
    /// Joints: the coupling of tension and bending is not included.
    Unsymmetric,

    /// w/D < 3: the width correction is unconservative there.
    NarrowPlate,
    /// The strength without hole has to be the one under compression.
    CompressionStrength,
    /// No load n_x, therefore no reserve factor.
    NoLoad,
    /// The stress along the edge of the hole is larger, by this factor, at
    /// `angle` degrees to the load than at 90, where the criterion looks.
    OffAxisPeak { factor: f64, angle: f64 },

    /// Only this laminate and the bolt are checked, not the second part.
    ScopePlate,
    ScopeSingle,
    ScopeDouble,
    /// Compression: only bearing and bolt shear are checked.
    CompressionChecks,
    /// e/d < 3
    SmallEdgeDistance,
    /// w/d < 4
    SmallPitchWidth,
    /// d/t is not between 1 and 3.
    DiameterByThickness,
    /// Less than 40 % of the thickness are plies at 45 degrees.
    FewDiagonalPlies,

    /// Elastic analysis; ductile adhesives carry more.
    Elastic,
    /// Double lap: the peel stress is not calculated.
    NoPeel,
    /// A part is thicker than 3 mm: it may fail in peel itself.
    ThickPart,

    /// The strength of at least one wall cannot be judged: strengths missing.
    MissingStrength,
    /// b/t < 5: a wall is not thin.
    ThickWall,
    /// Flexural-torsional buckling is not checked.
    FlexuralTorsional,
    /// Normal force and bending together in column buckling are not included.
    BeamColumn,
    /// Buckling due to shear is not checked.
    ShearBuckling,
    /// Warping is not included.
    Warping,

    /// Without these there is no shear stiffness H.
    MissingStiffness { properties: Vec<MaterialProperty> },
    /// Without these there is no reserve factor.
    MissingInterlaminarStrength { properties: Vec<MaterialProperty> },
    /// Unsymmetric laminate: the membrane forces are taken not to change along
    /// the plate.
    MembraneForces,
    /// Calculated afterwards from the transverse forces; ABD and strains do not
    /// change. Not valid at free edges and near point loads.
    ShearScope,

    /// Temperature and moisture alone exceed the strength.
    ResidualStresses,

    /// Without a moment there is no stress across the plies.
    CornerUnloaded,
    /// The moment closes the corner.
    CornerClosing,
    /// Inner radius smaller than the thickness: beam theory is only an
    /// approximation.
    TightCorner,
    /// Unsymmetric laminate: ply 1 lies outside.
    FirstPlyOutside,
    /// Pure moment without transverse force; residual stresses from curing are
    /// not included.
    CornerScope,

    /// r/t < 10: too thick for the theory of thin shells.
    ThickTube,
    /// Unsymmetric laminate: the coupling matrix B is included, bending at the
    /// ends is not.
    TubeUnsymmetric,
    /// Something compresses the wall, but buckling is not checked without the
    /// length.
    NoLength,
    /// Only so many values: A- and B-basis are for orientation only.
    VeryFewValues { count: usize },
    /// Too few values for a B-basis.
    FewValues { count: usize, recommended: usize },
    /// All values are equal: there is no A- or B-basis.
    EqualValues,
    /// All values are equal: A- and B-basis follow from the modified CV only.
    EqualValuesModified,
    /// The values are not normally distributed, A- and B-basis are not valid.
    NotNormal,
    /// With fewer values than this the test for a normal distribution hardly
    /// detects anything.
    WeakTest { recommended: usize },
    /// The scatter is so large that the A- or B-basis is not positive.
    BasisNotPositive,
    /// One batch assumed; no replacement for an evaluation after CMH-17 with
    /// several.
    OneBatch,

    /// Fibre volume fractions above this can hardly be made.
    HighFibreVolume { limit: f64 },
    /// Calculated without voids. The stiffnesses must belong to the same fibre
    /// volume fraction.
    NoVoids,

    /// The couplings 16 and 26 reduce the axial buckling load by so many per
    /// cent. Simplified formulas do not show this.
    Coupling { percent: f64 },
}

/// The input of `field` if it is finite and greater than zero.
fn positive(field: &str, value: f64) -> Result<f64, DetailError> {
    allowed(field, value, value > 0.0)
}

/// The same for one that may be missing.
fn positive_if_given(field: &str, value: Option<f64>) -> Result<Option<f64>, DetailError> {
    value.map(|v| positive(field, v)).transpose()
}

fn allowed(field: &str, value: f64, condition: bool) -> Result<f64, DetailError> {
    if value.is_finite() && condition {
        Ok(value)
    } else {
        Err(DetailError::Value { field: field.to_string() })
    }
}

fn check_laminate(laminate: &CltLaminate) -> Result<(), DetailError> {
    if laminate.layers().is_empty() || !(laminate.tges() > 0.0) {
        return Err(core(CutoutError::EmptyLaminate));
    }
    Ok(())
}

/// The smallest reserve factor of all plies under these loads: infinite when
/// nothing fails, NaN as soon as one ply cannot be judged.
fn first_ply_factor(
    laminate: &CltLaminate,
    mut loads: Loads,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<f64, DetailError> {
    let mut strains = Strains::default();
    determine_values(laminate, &mut loads, &mut strains, &[false; 6]);
    let layers = get_layer_results(laminate, &loads, &strains, materials, criteria).map_err(core)?;
    let factors = layers.iter().flat_map(|l| {
        // With extra criteria the governing factor alone would hide one that
        // could not be determined.
        let extra = l.by_criterion.iter().flat_map(|c| [&c.rr_lower, &c.rr_upper]);
        [&l.rr_lower, &l.rr_upper].into_iter().chain(extra).map(|rf| rf.minimal_reserve_factor)
    });
    Ok(factors.fold(f64::INFINITY, |min, factor| if factor.is_nan() { f64::NAN } else if factor < min { factor } else { min }))
}
