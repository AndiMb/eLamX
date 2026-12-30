//! Reading and writing `.elamx` project files.
//!
//! `.elamx` is the original program's own XML format, and it stays this
//! crate's format too: a project written here opens in eLamX 3.x and vice
//! versa. That is worth more than a cleaner schema would be - it is what lets
//! the desktop and the web version share files.
//!
//! Reference: eLamX2/File_Support/src/de/elamx/filesupport/{eLamXFileDataObject,
//! LaminateLoadSaveImpl,DefaultMaterialLoadSaveImpl}.java plus one
//! `LoadSaveLaminateHook` per calculation module.
//!
//! What is covered: materials (including the micromechanic ones and the
//! fibres and matrices they are built from), laminates with their layers, CLT
//! calculations, buckling, deformation, vibration, last-ply-failure and
//! pressure-vessel analyses -
//! everything the ported calculation modules need. Everything else is
//! **preserved verbatim** on read and written back unchanged, so opening and
//! saving a file in the web version does not silently destroy what the desktop
//! put there. That holds at both levels the format has: module data under a
//! laminate and whole sections under the root. Fields and attributes this crate
//! does not know inside something it does read are kept as well (see
//! `unknown`), and the user is told, because they may matter to the analysis.

mod details;
pub mod naming;
mod read;
mod reduced;
mod sandwich;
mod unknown;
mod version;
mod web_extension;
mod write;

pub use read::{read_elamx, ReadError};
pub use reduced::read_elamxb;
pub use web_extension::{
    ComparisonState, ComparisonVariant, ReportTemplate, ImportNotice, LayerCriteriaEntry,
    LoadCaseRef, MatrixSpec, SavedDraping, SavedDrapingInput, SavedDrapingVariant, Snapshot, SnapshotLoadCase, StaleLayerCriteriaReason, Study, SweepSpec,
    Variation, WebExtension, OptimizationShearEntry,
    WEB_EXTENSION_SCHEMA, WEB_EXTENSION_TAG,
};
pub use unknown::{Unknown, UnknownAttribute, UnknownInside};
pub use write::write_elamx;

use crate::clt::{LastPlyFailureInput, Loads, PressureVesselInput, Strains};
use crate::micromechanics::{Fibre, MatrixMaterial};
use crate::model::{Laminate, Material};
use crate::plate::{BucklingInput, DeformationInput, VibrationInput};
use crate::cutout::CutoutInput;
use crate::detail::coupon::CouponInput;
use crate::detail::interlaminar::TransverseForces;
use crate::detail::bolted_joint::BoltedJointInput;
use crate::detail::bonded_joint::BondedJointInput;
use crate::detail::profile::ProfileInput;
use crate::optimization::OptimizationInput;
use crate::sandwich::SandwichInput;
use crate::spring_in::SpringInInput;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A whole `.elamx` document.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct Project {
    /// Format version from the `<elamx version="...">` attribute, as read. What
    /// is written goes by the content alone, see `project::version`.
    pub version: String,
    pub materials: Vec<Material>,
    /// Fibre materials, from `<fibres>`. Not ply materials: they only exist to
    /// be combined with a matrix into one.
    #[serde(default)]
    pub fibres: Vec<Fibre>,
    /// Matrix materials, from `<matrices>`.
    #[serde(default)]
    pub matrices: Vec<MatrixMaterial>,
    pub laminates: Vec<ProjectLaminate>,
    /// Top-level sections this crate does not model, as raw XML in file order.
    #[serde(default)]
    pub unsupported_sections: Vec<RawElement>,
    /// `<optimizations>`, which is a PROJECT-level section rather than a
    /// laminate module: a search is not about a stack, it is looking for one.
    #[serde(default)]
    pub optimizations: Vec<NamedOptimization>,
    /// `<coupontests>`: series of tests, evaluated for the whole project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<NamedCouponTest>>"))]
    pub coupon_tests: Vec<NamedCouponTest>,
    /// `<sandwiches>`: sandwich plates and bending specimens.
    #[serde(default)]
    pub sandwiches: Vec<NamedSandwich>,
    /// What stood in `<sandwiches>` and could not be read, as raw XML; each has a
    /// notice.
    #[serde(default)]
    pub unsupported_sandwiches: Vec<RawElement>,
    /// `<webExtension>`: what only the web version uses. `None` when the file
    /// had none it could read - one of an unknown schema stays in
    /// `unsupported_sections` instead, see `project::web_extension`.
    #[serde(default)]
    pub web_extension: Option<WebExtension>,
    /// What the reader could not use, for the UI to report. Filled on read and
    /// ignored on write.
    #[serde(default)]
    pub import_notices: Vec<ImportNotice>,
    /// Attributes and elements the file has on the root, the sections and
    /// everything with an id, and this crate does not know. The keys are
    /// `elamx`, the name of the section, `material/<id>` (likewise `fibre`,
    /// `matrix`, `laminate`) and `laminate/<id>/layer/<id>`; to be handed back
    /// as they came. An entry whose element is gone is not written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<BTreeMap<String, Unknown>>"))]
    pub unknown: BTreeMap<String, Unknown>,
}

/// One series of tests.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedCouponTest {
    pub name: String,
    pub input: CouponInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One saved search.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedOptimization {
    pub name: String,
    /// Which of the four searches to run, by the code `optimization` uses.
    pub optimizer: String,
    /// eLamX's own id for the angle-set preset the user picked.
    ///
    /// Purely a UI memory - nothing computes with it, and the angles
    /// themselves are stored beside it. Carried so that reopening a project
    /// shows the same preset selected rather than "custom".
    pub angle_type: i32,
    pub input: OptimizationInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One sandwich analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedSandwich {
    pub name: String,
    pub input: SandwichPanel,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// What a sandwich is made of: its faces are laminates of the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct SandwichPanel {
    /// The laminate of the upper face, by its uuid; the file may name one that is
    /// gone.
    pub upper_laminate: Option<String>,
    /// The laminate of the lower face when it is not `mirrored`.
    pub lower_laminate: Option<String>,
    /// The lower face is the upper one in reverse order.
    pub mirrored: bool,
    pub values: SandwichInput,
}

/// A laminate together with the module data attached to it. The original
/// allows SEVERAL named instances per module type ("Berechnung", "Berechnung2"),
/// which is how one compares load cases on the same stack - hence lists, not
/// single values.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ProjectLaminate {
    pub laminate: Laminate,
    pub calculations: Vec<NamedCalculation>,
    pub bucklings: Vec<NamedBuckling>,
    #[serde(default)]
    pub last_ply_failures: Vec<NamedLastPlyFailure>,
    #[serde(default)]
    pub pressure_vessels: Vec<NamedPressureVessel>,
    #[serde(default)]
    pub deformations: Vec<NamedDeformation>,
    #[serde(default)]
    pub vibrations: Vec<NamedVibration>,
    #[serde(default)]
    pub spring_ins: Vec<NamedSpringIn>,
    #[serde(default)]
    pub cutouts: Vec<NamedCutout>,
    #[serde(default)]
    pub bolted_joints: Vec<NamedBoltedJoint>,
    #[serde(default)]
    pub bonded_joints: Vec<NamedBondedJoint>,
    #[serde(default)]
    pub profiles: Vec<NamedProfile>,
    /// Module data from modules this crate does not implement, kept as raw XML
    /// so a read/write cycle is lossless. Order is the order in the file.
    #[serde(default)]
    pub unsupported_modules: Vec<RawElement>,
}

/// One CLT load case.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedCalculation {
    pub name: String,
    pub loads: Loads,
    pub strains: Strains,
    /// Per degree of freedom: `true` prescribes the strain, `false` the load.
    pub use_strain: [bool; 6],
    /// Whether the reserve factors apply to the mechanical loads only, with
    /// the thermal and moisture loads held at their value.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
    pub keep_hygrothermal_constant: bool,
    /// For the shear between the plies; the rest of the calculation does not
    /// use it.
    #[serde(default, skip_serializing_if = "TransverseForces::is_zero")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<TransverseForces>"))]
    pub transverse: TransverseForces,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One plate-buckling analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedBuckling {
    pub name: String,
    pub input: BucklingInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One last-ply-failure analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedLastPlyFailure {
    pub name: String,
    pub input: LastPlyFailureInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One pressure-vessel analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedPressureVessel {
    pub name: String,
    pub input: PressureVesselInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One plate-deformation analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedDeformation {
    pub name: String,
    pub input: DeformationInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One plate-vibration analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedVibration {
    pub name: String,
    pub input: VibrationInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One spring-in analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedSpringIn {
    pub name: String,
    pub input: SpringInInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One cutout analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedCutout {
    pub name: String,
    pub input: CutoutInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One bolted joint of this laminate and a second part.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedBoltedJoint {
    pub name: String,
    pub input: BoltedJointInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One bonded joint of this laminate and a second part.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedBondedJoint {
    pub name: String,
    pub input: BondedJointInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// One profile with webs of this laminate.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NamedProfile {
    pub name: String,
    pub input: ProfileInput,
    /// What the file has here beyond the input, to be handed back as it came.
    #[serde(default, skip_serializing_if = "Unknown::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Unknown>"))]
    pub unknown: Unknown,
}

/// An element this crate does not interpret, kept verbatim so that a read/
/// write cycle does not drop it. Used at two levels: under `<laminate>` for
/// module data and under `<elamx>` for whole sections.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct RawElement {
    /// Element name, e.g. `springIn` or `fibres`.
    pub tag: String,
    /// The element as it stood in the file, including its own tag.
    pub xml: String,
}
