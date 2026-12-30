//! The details as calls with JSON in and out. They stand here rather than in
//! the bindings, so that whichever WebAssembly module carries them only has to
//! pass the strings on.
//!
//! Every error is a [`DetailError`] as JSON, too.

use super::bolted_joint::{BoltedJointInput, BoltedJointResult};
use super::bonded_joint::{BondedJointInput, BondedJointResult};
use super::corner::CornerResult;
use super::coupon::{CouponInput, CouponResult, TakeOver};
use super::interlaminar::{InterlaminarResult, TransverseForces};
use super::notch::NotchResult;
use super::ply_thickness::{PlyThicknessInput, PlyThicknessResult};
use super::profile::{ProfileInput, ProfileResult, ProfileSide, StiffenerSection};
use super::strength::{LoadCase, StrengthResult};
use super::tube::TubeResult;
use super::{bolted_joint, bonded_joint, core, corner, coupon, interlaminar, notch, ply_thickness, profile, raw, strength, tube, DetailError};
use crate::clt::{CltLaminate, PressureVesselInput};
use crate::cutout::CutoutInput;
use crate::failure::default_criterion_registry;
use crate::model::{Laminate, Material};
use crate::plate::{Stiffener, StiffenerDirection};
use crate::raw::Quantity;
use crate::spring_in::SpringInInput;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

type Materials = HashMap<String, Material>;

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NotchRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub input: CutoutInput,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct NotchCalibrationRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub input: CutoutInput,
    /// Measured strength of a specimen with this hole, in MPa.
    pub measured: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct FirstPlyFailureRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    /// Under compression in x instead of tension.
    pub compression: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BoltedJointRequest {
    pub laminate: Laminate,
    /// The laminate `input` names, if it names one.
    #[serde(default)]
    pub partner: Option<Laminate>,
    pub materials: Materials,
    pub input: BoltedJointInput,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BondedJointRequest {
    pub laminate: Laminate,
    /// The laminate `input` names, if it names one.
    #[serde(default)]
    pub partner: Option<Laminate>,
    pub materials: Materials,
    pub input: BondedJointInput,
}

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ProfileRequest {
    /// Of the webs.
    pub laminate: Laminate,
    /// The laminate `input` names, if it names one.
    #[serde(default)]
    pub flange: Option<Laminate>,
    pub materials: Materials,
    pub input: ProfileInput,
}

/// Makes a stiffener of a profile that has been calculated.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ProfileStiffenerRequest {
    /// `stiffener` of the profile's result.
    pub section: StiffenerSection,
    pub name: String,
    pub direction: StiffenerDirection,
    /// Distance from the middle of the plate, in mm.
    pub position: f64,
    /// The side of the profile that lies on the plate.
    pub side: ProfileSide,
    /// Size of the plate across the stiffener, in mm: its width for one along
    /// x, its length for one along y.
    pub extent: f64,
}

/// One load case with the strength of its plies.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct StrengthRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub input: LoadCase,
}

/// All load cases of a laminate.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LoadCasesRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub cases: Vec<LoadCase>,
}

/// Shear between the plies.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct InterlaminarRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub input: TransverseForces,
}

/// Unfolding of the corner whose spring-in `input` describes.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CornerRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub input: SpringInInput,
}

/// A tube or vessel under all its loads.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct TubeRequest {
    pub laminate: Laminate,
    pub materials: Materials,
    pub input: PressureVesselInput,
}

/// The evaluation of a series of tests.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CouponRequest {
    pub input: CouponInput,
}

/// A material with a strength from tests.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct TakeOverRequest {
    pub input: CouponInput,
    pub material: Material,
    pub take_over: TakeOver,
}

/// Thickness or fibre volume fraction of a ply.
#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct PlyThicknessRequest {
    pub input: PlyThicknessInput,
}

fn read<R: DeserializeOwned>(json: &str) -> Result<R, DetailError> {
    serde_json::from_str(json).map_err(|e| DetailError::Request { reason: e.to_string() })
}

fn write(value: &impl Serialize) -> Result<String, DetailError> {
    serde_json::to_string(value).map_err(core)
}

fn stack(laminate: &Laminate, materials: &Materials) -> Result<CltLaminate, DetailError> {
    CltLaminate::new(laminate, materials).map_err(core)
}

/// The second laminate if one is asked for - that very one, not whatever came
/// along with the request.
fn second(wanted: Option<&str>, given: &Option<Laminate>, materials: &Materials) -> Result<Option<CltLaminate>, DetailError> {
    let Some(uuid) = wanted else { return Ok(None) };
    match given {
        Some(laminate) if laminate.id == uuid => stack(laminate, materials).map(Some),
        _ => Err(DetailError::MissingLaminate { uuid: uuid.to_string() }),
    }
}

impl NotchRequest {
    fn run(&self) -> Result<NotchResult, DetailError> {
        notch::calculate(&stack(&self.laminate, &self.materials)?, &self.input)
    }
}

impl BoltedJointRequest {
    fn run(&self) -> Result<BoltedJointResult, DetailError> {
        let partner = second(self.input.partner_uuid(), &self.partner, &self.materials)?;
        bolted_joint::calculate(&stack(&self.laminate, &self.materials)?, partner.as_ref(), &self.input)
    }
}

impl BondedJointRequest {
    fn run(&self) -> Result<BondedJointResult, DetailError> {
        let partner = second(self.input.partner_uuid(), &self.partner, &self.materials)?;
        bonded_joint::calculate(&stack(&self.laminate, &self.materials)?, partner.as_ref(), &self.input)
    }
}

impl ProfileRequest {
    fn run(&self) -> Result<ProfileResult, DetailError> {
        let flange = second(self.input.flange_uuid(), &self.flange, &self.materials)?;
        let web = stack(&self.laminate, &self.materials)?;
        profile::calculate(&web, flange.as_ref(), &self.input, &self.materials, &default_criterion_registry())
    }
}

impl StrengthRequest {
    fn run(&self) -> Result<StrengthResult, DetailError> {
        let laminate = stack(&self.laminate, &self.materials)?;
        strength::calculate(&laminate, &self.materials, &default_criterion_registry(), &self.input)
    }
}

impl InterlaminarRequest {
    fn run(&self) -> Result<InterlaminarResult, DetailError> {
        interlaminar::calculate(&stack(&self.laminate, &self.materials)?, &self.materials, &self.input)
    }
}

impl CornerRequest {
    fn run(&self) -> Result<CornerResult, DetailError> {
        corner::calculate(&stack(&self.laminate, &self.materials)?, &self.materials, &self.input)
    }
}

impl TubeRequest {
    fn run(&self) -> Result<TubeResult, DetailError> {
        let laminate = stack(&self.laminate, &self.materials)?;
        tube::calculate(&laminate, &self.materials, &default_criterion_registry(), &self.input)
    }
}

impl CouponRequest {
    fn run(&self) -> Result<CouponResult, DetailError> {
        coupon::evaluate(&self.input)
    }
}

impl PlyThicknessRequest {
    fn run(&self) -> Result<PlyThicknessResult, DetailError> {
        ply_thickness::calculate(&self.input)
    }
}

/// [`NotchRequest`] to [`NotchResult`].
pub fn compute_notch(json: &str) -> Result<String, DetailError> {
    write(&read::<NotchRequest>(json)?.run()?)
}

/// [`NotchCalibrationRequest`] to the distance d0 or a0 in mm.
pub fn calibrate_notch_distance(json: &str) -> Result<String, DetailError> {
    let r: NotchCalibrationRequest = read(json)?;
    write(&notch::calibrate_distance(&stack(&r.laminate, &r.materials)?, &r.input, r.measured)?)
}

/// [`FirstPlyFailureRequest`] to a stress in MPa.
pub fn compute_first_ply_failure_stress(json: &str) -> Result<String, DetailError> {
    let r: FirstPlyFailureRequest = read(json)?;
    let laminate = stack(&r.laminate, &r.materials)?;
    write(&notch::first_ply_failure_stress(&laminate, r.compression, &r.materials, &default_criterion_registry())?)
}

/// [`BoltedJointRequest`] to [`BoltedJointResult`].
pub fn compute_bolted_joint(json: &str) -> Result<String, DetailError> {
    write(&read::<BoltedJointRequest>(json)?.run()?)
}

/// [`BondedJointRequest`] to [`BondedJointResult`].
pub fn compute_bonded_joint(json: &str) -> Result<String, DetailError> {
    write(&read::<BondedJointRequest>(json)?.run()?)
}

/// [`ProfileRequest`] to [`ProfileResult`].
pub fn compute_profile(json: &str) -> Result<String, DetailError> {
    write(&read::<ProfileRequest>(json)?.run()?)
}

/// [`ProfileStiffenerRequest`] to [`Stiffener`].
pub fn profile_to_stiffener(json: &str) -> Result<String, DetailError> {
    let r: ProfileStiffenerRequest = read(json)?;
    let stiffener: Stiffener = r.section.to_stiffener(&r.name, r.direction, r.position, r.side, r.extent)?;
    write(&stiffener)
}

/// [`StrengthRequest`] to [`StrengthResult`].
pub fn compute_strength(json: &str) -> Result<String, DetailError> {
    write(&read::<StrengthRequest>(json)?.run()?)
}

/// [`LoadCasesRequest`] to `LoadCasesResult`.
pub fn compute_load_cases(json: &str) -> Result<String, DetailError> {
    let r: LoadCasesRequest = read(json)?;
    let laminate = stack(&r.laminate, &r.materials)?;
    write(&strength::overview(&laminate, &r.materials, &default_criterion_registry(), &r.cases))
}

/// [`InterlaminarRequest`] to [`InterlaminarResult`].
pub fn compute_interlaminar_shear(json: &str) -> Result<String, DetailError> {
    write(&read::<InterlaminarRequest>(json)?.run()?)
}

/// [`CornerRequest`] to [`CornerResult`].
pub fn compute_corner_unfolding(json: &str) -> Result<String, DetailError> {
    write(&read::<CornerRequest>(json)?.run()?)
}

/// [`TubeRequest`] to [`TubeResult`].
pub fn compute_tube(json: &str) -> Result<String, DetailError> {
    write(&read::<TubeRequest>(json)?.run()?)
}

/// [`CouponRequest`] to [`CouponResult`].
pub fn compute_coupon_test(json: &str) -> Result<String, DetailError> {
    write(&read::<CouponRequest>(json)?.run()?)
}

/// [`TakeOverRequest`] to the new `Material`.
pub fn take_over_strength(json: &str) -> Result<String, DetailError> {
    let r: TakeOverRequest = read(json)?;
    write(&coupon::take_over(&r.input, &r.material, &r.take_over)?)
}

/// [`PlyThicknessRequest`] to [`PlyThicknessResult`].
pub fn compute_ply_thickness(json: &str) -> Result<String, DetailError> {
    write(&read::<PlyThicknessRequest>(json)?.run()?)
}

/// The input with all defaults, the ordinary answer and the raw data.
pub type RawParts = (serde_json::Value, String, Vec<Quantity>);

/// Raw data of the call `method`, `None` if it is none of those here.
pub fn raw(method: &str, json: &str) -> Option<Result<RawParts, DetailError>> {
    fn parts<R: DeserializeOwned + Serialize, T: Serialize>(
        json: &str,
        run: impl Fn(&R) -> Result<T, DetailError>,
        quantities: impl Fn(&R, &T) -> Vec<Quantity>,
    ) -> Result<RawParts, DetailError> {
        let request: R = read(json)?;
        let result = run(&request)?;
        Ok((serde_json::to_value(&request).map_err(core)?, write(&result)?, quantities(&request, &result)))
    }
    Some(match method {
        "compute_notch" => parts(json, NotchRequest::run, |r, result| raw::notch(&r.input, result)),
        "compute_bolted_joint" => parts(json, BoltedJointRequest::run, |r, result| raw::bolted_joint(&r.input, result)),
        "compute_bonded_joint" => parts(json, BondedJointRequest::run, |r, result| raw::bonded_joint(&r.input, result)),
        "compute_profile" => parts(json, ProfileRequest::run, |r, result| raw::profile(&r.input, result)),
        "compute_strength" => parts(json, StrengthRequest::run, |r, result| {
            stack(&r.laminate, &r.materials).map(|laminate| raw::strength(&laminate, result)).unwrap_or_default()
        }),
        "compute_interlaminar_shear" => parts(json, InterlaminarRequest::run, |r, result| raw::interlaminar(&r.input, result)),
        "compute_corner_unfolding" => parts(json, CornerRequest::run, |r, result| {
            let laminate = stack(&r.laminate, &r.materials);
            let smeared = laminate.map(|l| corner::Smeared::new(&l, &r.materials, &r.input));
            smeared.map(|smeared| raw::corner(r.input.opening_moment, &smeared, result)).unwrap_or_default()
        }),
        "compute_tube" => parts(json, TubeRequest::run, |r, result| raw::tube(&r.input, result)),
        "compute_coupon_test" => parts(json, CouponRequest::run, |r, result| raw::coupon(&r.input, result)),
        "compute_ply_thickness" => parts(json, PlyThicknessRequest::run, |r, result| raw::ply(&r.input, result)),
        _ => return None,
    })
}
