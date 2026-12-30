//! Everything a calculation used and passed through, on request.
//!
//! `compute_raw` takes the request of an ordinary entry point and answers with
//! `RawData`: the input as the core understood it, the ordinary answer, and
//! every quantity in between. It calculates again; the ordinary calls stay as
//! fast as they are.

use super::*;
use elamx_core::raw::{CoreVersion, Quantity, RawData, RawOptions, Text};
use elamx_core::{detail, raw_clt, raw_misc, raw_optimization, raw_plate};
use serde::de::DeserializeOwned;

/// Name and version of the core, and the eLamX version its results are checked
/// against (`CoreVersion` as JSON).
#[wasm_bindgen]
pub fn core_version() -> String {
    serde_json::to_string(&CoreVersion::current()).unwrap_or_default()
}

/// The raw data of a calculation. `method` is the name of the ordinary entry
/// point, `request_json` its request (`compute_angle_sweep` takes its second
/// argument as `delta_angle_deg` in the request), `options_json` a
/// `RawOptions`: `{}` or `{"matrices": true, "eigenvectors": true}`.
#[wasm_bindgen]
pub fn compute_raw(method: &str, request_json: &str, options_json: &str) -> Result<String, JsValue> {
    compute_raw_impl(method, request_json, options_json).map_err(|e| JsValue::from_str(&e))
}

#[derive(Serialize, Deserialize)]
struct RawAngleSweep {
    #[serde(flatten)]
    request: AngleSweepRequest,
    delta_angle_deg: f64,
}

/// The request, and what it is with all defaults filled in.
fn read<R: DeserializeOwned + Serialize>(json: &str) -> Result<(R, serde_json::Value), String> {
    let request: R = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let input = serde_json::to_value(&request).map_err(|e| e.to_string())?;
    Ok((request, input))
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

type Details = (Vec<Quantity>, Vec<Text>);

pub(crate) fn compute_raw_impl(method: &str, request_json: &str, options_json: &str) -> Result<String, String> {
    let options: RawOptions = serde_json::from_str(options_json).map_err(|e| e.to_string())?;
    let criteria = default_criterion_registry();
    let stack = |laminate: &Laminate, materials: &HashMap<String, Material>| CltLaminate::new(laminate, materials).map_err(text);

    let (input, result, (quantities, notes)): (serde_json::Value, String, Details) = match method {
        "compute_clt" => {
            let (r, input) = read::<CltRequest>(request_json)?;
            let quantities = raw_clt::clt(
                &r.laminate, &r.materials, &criteria, &r.loads, &r.strains, &r.use_strain, r.keep_hygrothermal_constant, &r.transverse,
            )?;
            (input, compute_clt_impl(request_json)?, (quantities, Vec::new()))
        }
        "compute_angle_sweep" => {
            let (r, input) = read::<RawAngleSweep>(request_json)?;
            let result = compute_angle_sweep_impl(request_json, r.delta_angle_deg)?;
            let quantities = raw_clt::angle_sweep(&r.request.laminate, &r.request.materials, r.delta_angle_deg)?;
            (input, result, (quantities, Vec::new()))
        }
        "compute_last_ply_failure" => {
            let (r, input) = read::<LastPlyFailureRequest>(request_json)?;
            let quantities = raw_clt::last_ply_failure(&r.laminate, &r.materials, &criteria, &r.input)?;
            (input, compute_last_ply_failure_impl(request_json)?, (quantities, Vec::new()))
        }
        "compute_pressure_vessel" => {
            let (r, input) = read::<PressureVesselRequest>(request_json)?;
            let quantities = raw_clt::pressure_vessel(&r.laminate, &r.materials, &criteria, &r.input)?;
            (input, compute_pressure_vessel_impl(request_json)?, (quantities, Vec::new()))
        }
        "compute_failure_envelope" => {
            let (r, input) = read::<FailureEnvelopeRequest>(request_json)?;
            let result = compute_failure_envelope_impl(request_json)?;
            let quantities = raw_clt::material_failure_body(&r.material, criteria[&r.criterion_id].as_ref(), r.quality)?;
            (input, result, (quantities, Vec::new()))
        }
        "compute_laminate_envelope" => {
            let (r, input) = read::<LaminateEnvelopeRequest>(request_json)?;
            let result = compute_laminate_envelope_impl(request_json)?;
            let quantities = raw_clt::laminate_failure_body(&r.laminate, &r.materials, &criteria, &r.input)?;
            (input, result, (quantities, Vec::new()))
        }
        "compute_carpet_plot" => {
            let (r, input) = read::<CarpetRequest>(request_json)?;
            let result = compute_carpet_plot_impl(request_json)?;
            (input, result, (raw_clt::carpet(&r.material, r.value), Vec::new()))
        }
        "compute_buckling" => {
            let (r, input) = read::<BucklingRequest>(request_json)?;
            let details = raw_plate::buckling(&stack(&r.laminate, &r.materials)?, &r.materials, &r.input, &options)?;
            (input, compute_buckling_impl(request_json)?, details)
        }
        "compute_vibration" => {
            let (r, input) = read::<VibrationRequest>(request_json)?;
            let details = raw_plate::vibration(&stack(&r.laminate, &r.materials)?, &r.materials, &r.input, &options)?;
            (input, compute_vibration_impl(request_json)?, details)
        }
        "compute_deformation" => {
            let (r, input) = read::<DeformationRequest>(request_json)?;
            let details = raw_plate::deformation(&stack(&r.laminate, &r.materials)?, &r.materials, &r.input, &options)?;
            (input, compute_deformation_impl(request_json)?, details)
        }
        "compute_cutout" => {
            let (r, input) = read::<CutoutRequest>(request_json)?;
            let quantities = raw_misc::cutout(&stack(&r.laminate, &r.materials)?, &r.input).map_err(text)?;
            (input, compute_cutout_impl(request_json)?, (quantities, Vec::new()))
        }
        "compute_spring_in" => {
            let (r, input) = read::<SpringInRequest>(request_json)?;
            let quantities = raw_misc::spring_in(&stack(&r.laminate, &r.materials)?, &r.input).map_err(text)?;
            (input, compute_spring_in_impl(request_json)?, (quantities, Vec::new()))
        }
        "resolve_micromechanics" => {
            let (r, input) = read::<MicroMechanicsRequest>(request_json)?;
            let result = resolve_micromechanics_impl(request_json)?;
            let mut quantities = Vec::new();
            // The names say which material they belong to, unless there is one.
            let several = r.materials.iter().filter(|m| m.micro.is_some()).count() > 1;
            for (number, material) in r.materials.iter().enumerate() {
                let Some(micro) = &material.micro else { continue };
                let fibre = r.fibres.iter().find(|f| f.id == micro.fibre_id);
                let matrix = r.matrices.iter().find(|m| m.id == micro.matrix_id);
                let (Some(fibre), Some(matrix)) = (fibre, matrix) else { continue };
                for mut quantity in raw_misc::micromechanics(fibre, matrix, micro) {
                    if several {
                        quantity.id = quantity.id.replacen("micro.", &format!("micro.{}.", number + 1), 1);
                        quantity.name.de = format!("{}: {}", material.name, quantity.name.de);
                        quantity.name.en = format!("{}: {}", material.name, quantity.name.en);
                    }
                    quantities.push(quantity);
                }
            }
            (input, result, (quantities, Vec::new()))
        }
        "optimize" => {
            let (r, input) = read::<OptimizationRequest>(request_json)?;
            let (result, quantities, notes) =
                raw_optimization::optimization(r.method(), &r.input, &r.materials, &criteria, r.budget).map_err(text)?;
            (input, serde_json::to_string(&result).map_err(text)?, (quantities, notes))
        }
        other => {
            let parts = detail::requests::raw(other, request_json);
            let (input, result, quantities) = parts.ok_or_else(|| format!("there are no raw data for '{other}'"))?.map_err(text)?;
            (input, result, (quantities, Vec::new()))
        }
    };
    let mut raw = RawData::new(method, input, serde_json::from_str(&result).map_err(text)?);
    raw.quantities = quantities;
    raw.notes = notes;
    serde_json::to_string(&raw).map_err(text)
}
