//! Notched strength, joints, profiles, strength of load cases, shear between
//! the plies and unfolding of corners: the calls of
//! `elamx_core::detail::requests`, which describes requests and answers.
//!
//! Unlike the other calls these throw a `DetailError` as JSON: a code and its
//! values, for the interface to put into words.

use elamx_core::detail::{requests, DetailError};
use wasm_bindgen::prelude::*;

pub(crate) type Call = fn(&str) -> Result<String, DetailError>;

fn run(call: Call, request_json: &str) -> Result<String, JsValue> {
    call(request_json).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Strength of a laminate with a circular hole (`NotchRequest` to `NotchResult`).
#[wasm_bindgen]
pub fn compute_notch(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_notch, request_json)
}

/// The distance d0 or a0 that leads to a measured strength
/// (`NotchCalibrationRequest` to a number in mm).
#[wasm_bindgen]
pub fn calibrate_notch_distance(request_json: &str) -> Result<String, JsValue> {
    run(requests::calibrate_notch_distance, request_json)
}

/// The stress n_x/t at which the first ply fails (`FirstPlyFailureRequest` to a
/// number in MPa).
#[wasm_bindgen]
pub fn compute_first_ply_failure_stress(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_first_ply_failure_stress, request_json)
}

/// `BoltedJointRequest` to `BoltedJointResult`.
#[wasm_bindgen]
pub fn compute_bolted_joint(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_bolted_joint, request_json)
}

/// `BondedJointRequest` to `BondedJointResult`.
#[wasm_bindgen]
pub fn compute_bonded_joint(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_bonded_joint, request_json)
}

/// `ProfileRequest` to `ProfileResult`.
#[wasm_bindgen]
pub fn compute_profile(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_profile, request_json)
}

/// An ordinary stiffener of a plate made of a profile
/// (`ProfileStiffenerRequest` to `Stiffener`).
#[wasm_bindgen]
pub fn profile_to_stiffener(request_json: &str) -> Result<String, JsValue> {
    run(requests::profile_to_stiffener, request_json)
}

/// One load case with the reserve factors at the top, middle and bottom of each
/// ply (`StrengthRequest` to `StrengthResult`).
#[wasm_bindgen]
pub fn compute_strength(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_strength, request_json)
}

/// All load cases of a laminate and the worst one (`LoadCasesRequest` to
/// `LoadCasesResult`).
#[wasm_bindgen]
pub fn compute_load_cases(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_load_cases, request_json)
}

/// Shear between the plies (`InterlaminarRequest` to `InterlaminarResult`).
#[wasm_bindgen]
pub fn compute_interlaminar_shear(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_interlaminar_shear, request_json)
}

/// Tension across the plies of a corner that is bent open (`CornerRequest` to
/// `CornerResult`).
#[wasm_bindgen]
pub fn compute_corner_unfolding(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_corner_unfolding, request_json)
}

/// A tube under axial force, bending, torsion and pressure, with buckling
/// (`TubeRequest` to `TubeResult`).
#[wasm_bindgen]
pub fn compute_tube(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_tube, request_json)
}

/// Mean, scatter, A- and B-basis of a series of tests (`CouponRequest` to
/// `CouponResult`).
#[wasm_bindgen]
pub fn compute_coupon_test(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_coupon_test, request_json)
}

/// A copy of a material with a strength from tests (`TakeOverRequest` to
/// `Material`).
#[wasm_bindgen]
pub fn take_over_strength(request_json: &str) -> Result<String, JsValue> {
    run(requests::take_over_strength, request_json)
}

/// Thickness and fibre volume fraction of a ply from the areal weight of its
/// fibres (`PlyThicknessRequest` to `PlyThicknessResult`).
#[wasm_bindgen]
pub fn compute_ply_thickness(request_json: &str) -> Result<String, JsValue> {
    run(requests::compute_ply_thickness, request_json)
}
