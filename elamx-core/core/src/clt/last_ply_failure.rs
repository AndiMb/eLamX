//! Last-ply failure: degrade the weakest ply, recompute, repeat.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory/src/de/elamx/clt/CLT_Calculator.java
//! (`determineValuesLastPlyFailure`) and .../lastplyfailure/LastPlyFailureInput.java.
//!
//! The applied load stays fixed. Each iteration solves the CLT problem, finds
//! the ply surface with the smallest reserve factor, and knocks that ply's
//! stiffness down by [`LastPlyFailureInput::degradation_factor`] - the matrix
//! moduli (E_nor, G) for an inter-fibre failure, E_par for a fibre failure.
//! A ply that fails a second time in the mode it was already degraded in ends
//! the analysis: nothing is left to take away from it.
//!
//! What comes out are load factors: at which multiple of the applied load the
//! first inter-fibre failure appears (`rf_first_iff`), the first fibre failure
//! (`rf_first_ff`), the critical strain is reached (`rf_first_epsilon`), and
//! the largest reserve factor seen along the whole degradation path
//! (`exceedance_factor`, `EF_LPF` in the original's output) - the last one
//! being the load factor the laminate ultimately survives.
//!
//! ## Temperature and moisture
//!
//! The plies keep their expansion coefficients, so `delta_t` and `delta_h` in
//! the loads act. By default every reserve factor scales them along with the
//! mechanical load; with
//! [`keep_hygrothermal_constant`](LastPlyFailureInput::keep_hygrothermal_constant)
//! it refers to the mechanical load alone.
//!
//! ## No answer
//!
//! A ply whose reserve factor cannot be determined - a strength is missing,
//! say - ends the analysis: which ply fails next is unknown. The step is
//! recorded, with NaN for its factor and the reason in the ply's results.
//!
//! ## Several criteria per ply
//!
//! A ply may carry extra criteria beside its primary one (see
//! `model::Layer::extra_criteria`); the original knows only one. The ply's
//! reserve factor is then the minimum over its list, and the degradation
//! follows the `failure_type` of the criterion that produced that minimum -
//! the GOVERNING one of the step. Nothing else changes: the "same mode again
//! ends the analysis" rule is still per ply. A list of one is the original
//! analysis bit for bit, since a later criterion has to be strictly smaller
//! to take over.

use super::calculator::{
    determine_values, layer_results_of_parts, LayerResult, LayerResultError, StrainParts,
};
use super::laminate::{CltLaminate, LaminateError};
use super::loads::Loads;
use super::strains::Strains;
use crate::failure::{CriterionRegistry, FailureType};
use crate::model::{Laminate, Layer, Material};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Everything the analysis needs besides the laminate itself.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LastPlyFailureInput {
    /// The applied load including `delta_t` and `delta_h`, held constant over
    /// the whole analysis.
    pub loads: Loads,
    /// Factor a degraded ply's stiffness is multiplied by (`degFac`). Within
    /// 0..=1; 0 counts as 1e-9.
    pub degradation_factor: f64,
    /// Fibre-direction strain treated as the allowable one (`epsAllow`), used
    /// for the strain-based reserve factor.
    pub epsilon_crit: f64,
    /// Knock-down applied to the reserve factor of an inter-fibre failure
    /// (`jA`), reflecting that a matrix crack is not yet a failed laminate.
    pub j_a: f64,
    /// Whether a fibre failure also degrades the ply's matrix moduli.
    pub degrade_all_on_fibre_failure: bool,
    /// Whether the reserve factors apply to the mechanical loads only, with
    /// the thermal and moisture loads held at their value.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
    pub keep_hygrothermal_constant: bool,
}

impl Default for LastPlyFailureInput {
    fn default() -> Self {
        // Mirrors the field initialisers of the Java LastPlyFailureInput.
        LastPlyFailureInput {
            loads: Loads::default(),
            degradation_factor: 0.000_001,
            epsilon_crit: 0.003,
            j_a: 1.0,
            degrade_all_on_fibre_failure: true,
            keep_hygrothermal_constant: false,
        }
    }
}

/// A reserve factor together with the iteration it was reached in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LastPlyFailureEvent {
    pub reserve_factor: f64,
    /// Zero-based iteration index, matching the original's output.
    pub iteration: usize,
}

/// One degradation step.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LastPlyFailureIteration {
    /// Every ply's stress/strain state and reserve factor, computed with the
    /// stiffnesses this iteration STARTED with (i.e. before its own
    /// degradation is applied).
    pub layer_results: Vec<LayerResult>,
    /// Which plies have been degraded for inter-fibre failure by the end of
    /// this iteration, in stacking order.
    pub matrix_failed: Vec<bool>,
    /// Which plies have been degraded for fibre failure by the end of this
    /// iteration, in stacking order.
    pub fibre_failed: Vec<bool>,
    /// Stacking-order number (1-based) of the ply degraded in this iteration.
    pub layer_number: usize,
    /// The governing reserve factor, already multiplied by `j_a` if this
    /// iteration's failure was an inter-fibre one.
    pub reserve_factor: f64,
    pub failure_name: String,
    pub failure_type: FailureType,
    /// Id of the criterion that governed this step (the degraded ply's own
    /// minimum over its criteria).
    pub criterion_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LastPlyFailureResult {
    /// The degradation path, oldest first.
    pub iterations: Vec<LastPlyFailureIteration>,
    /// Load factor of the first fibre failure.
    pub first_fibre_failure: Option<LastPlyFailureEvent>,
    /// Load factor of the first inter-fibre failure.
    pub first_matrix_failure: Option<LastPlyFailureEvent>,
    /// `epsilon_crit` divided by the largest fibre-direction strain in the
    /// first iteration that carries the load without failing.
    pub first_epsilon: Option<LastPlyFailureEvent>,
    /// The largest reserve factor along the path: the load factor at which the
    /// laminate finally fails (`EF_LPF`).
    pub exceedance_factor: Option<LastPlyFailureEvent>,
    /// Whether a fibre failure occurred before any inter-fibre failure did.
    pub fibre_before_matrix_failure: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LastPlyFailureError {
    /// The laminate has no layers, so there is nothing to degrade.
    NoLayers,
    /// There is no stiffness matrix to begin with.
    Laminate(LaminateError),
    /// The degradation factor is not within 0..=1.
    DegradationFactor(f64),
    /// The loads are not finite numbers, or too large for the strains to be.
    NotFinite,
    /// A ply could not be evaluated - see [`LayerResultError`].
    Layer(LayerResultError),
}

impl std::fmt::Display for LastPlyFailureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LastPlyFailureError::NoLayers => write!(f, "the laminate has no layers"),
            LastPlyFailureError::Laminate(e) => write!(f, "{e}"),
            LastPlyFailureError::DegradationFactor(value) => {
                write!(f, "the degradation factor {value} must be between 0 and 1")
            }
            LastPlyFailureError::NotFinite => {
                write!(f, "the loads or strains are not finite numbers or too large")
            }
            LastPlyFailureError::Layer(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LastPlyFailureError {}

impl From<LayerResultError> for LastPlyFailureError {
    fn from(e: LayerResultError) -> Self {
        LastPlyFailureError::Layer(e)
    }
}

/// The smallest factor the stiffness of a failed ply is multiplied with.
const MIN_DEGRADATION_FACTOR: f64 = 1.0e-9;

/// Relative distance up to which two plies count as equally loaded.
const TIE_TOLERANCE: f64 = 1.0e-9;

/// Whether a ply fails before the one found so far. A factor that could not be
/// determined comes first; of equally loaded plies it is the first one. Without
/// the tolerance rounding errors would decide, and with them the size of the
/// load about everything that follows.
fn fails_before(value: f64, best: f64) -> bool {
    !best.is_nan() && (value.is_nan() || value < best * (1.0 - TIE_TOLERANCE))
}

/// Runs the degradation loop. `materials` must contain every material the
/// laminate's layers reference; `criteria` every criterion they name.
pub fn calculate(
    laminate: &Laminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    input: &LastPlyFailureInput,
) -> Result<LastPlyFailureResult, LastPlyFailureError> {
    calculate_observed(laminate, materials, criteria, input, |_, _| {})
}

/// [`calculate`], showing `observe` the laminate and its strains at the start
/// of every step. The last call may belong to a step that is not in the
/// result, because it turned out to repeat a failure.
pub(crate) fn calculate_observed(
    laminate: &Laminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    input: &LastPlyFailureInput,
    mut observe: impl FnMut(&CltLaminate, &Strains),
) -> Result<LastPlyFailureResult, LastPlyFailureError> {
    if !(0.0..=1.0).contains(&input.degradation_factor) {
        return Err(LastPlyFailureError::DegradationFactor(input.degradation_factor));
    }
    // With exactly 0, nue21 = nue12 E2 / E1 would be 0/0 after fibre failure.
    let degradation_factor = input.degradation_factor.max(MIN_DEGRADATION_FACTOR);

    let (working_laminate, mut working_materials) = expand(laminate, materials)?;
    let layer_count = working_laminate.layers.len();
    // Every ply has a material of its own here, so the working laminate no
    // longer recognises blocks of equal plies.
    let embedded_thicknesses: Vec<f64> =
        laminate.all_layers().iter().map(|ply| ply.embedded_thickness).collect();

    let mut matrix_failed = vec![false; layer_count];
    let mut fibre_failed = vec![false; layer_count];

    let mut iterations: Vec<LastPlyFailureIteration> = Vec::with_capacity(2 * layer_count);
    let mut first_fibre_failure = None;
    let mut first_matrix_failure = None;
    let mut first_epsilon = None;
    let mut exceedance_factor: Option<LastPlyFailureEvent> = None;
    let mut fibre_before_matrix_failure = false;

    let mut loads = input.loads;
    let mut strains = Strains::default();

    // Two per ply is the upper bound: each ply can fail once in each mode.
    for iteration in 0..2 * layer_count {
        let mut clt = match CltLaminate::new(&working_laminate, &working_materials) {
            Ok(clt) => clt,
            // The rest of the laminate does not carry every load any more, so
            // there is no further load level.
            Err(_) if iteration > 0 => break,
            Err(e) => return Err(LastPlyFailureError::Laminate(e)),
        };
        for (layer, thickness) in clt.layers_mut().iter_mut().zip(&embedded_thicknesses) {
            layer.embedded_thickness = *thickness;
        }

        // Load control throughout - the Java input never exposes the
        // prescribed-strain flags its Loads/Strains pair would allow.
        determine_values(&clt, &mut loads, &mut strains, &[false; 6]);
        if !strains.epsilon_kappa_vector().iter().all(|v| v.is_finite()) {
            return Err(LastPlyFailureError::NotFinite);
        }
        observe(&clt, &strains);
        let parts = if input.keep_hygrothermal_constant {
            StrainParts::of(&clt, &loads, &strains, &[false; 6])
        } else {
            None
        };
        let layer_results =
            layer_results_of_parts(&clt, &loads, &strains, parts.as_ref(), &working_materials, criteria)?;

        let (governing, index, criterion_id) = governing_reserve_factor(&layer_results);
        let failure_type = governing.failure_type;
        let failure_name = governing.failure_name.clone();
        let minimal = governing.minimal_reserve_factor;
        let criterion_id = criterion_id.to_string();

        // The reserve factor of an inter-fibre failure is reported knocked
        // down by j_a; every other failure type is reported as computed.
        let mut j_a_applied = 1.0;
        let material = working_materials
            .get_mut(&material_id(index))
            .expect("every expanded ply has its own material");

        let exhausted = match failure_type {
            FailureType::MatrixFailure => {
                if matrix_failed[index] {
                    true
                } else {
                    material.e_nor *= degradation_factor;
                    material.g *= degradation_factor;
                    matrix_failed[index] = true;
                    j_a_applied = input.j_a;
                    false
                }
            }
            FailureType::FiberFailure => {
                if fibre_failed[index] {
                    true
                } else {
                    material.e_par *= degradation_factor;
                    fibre_failed[index] = true;
                    if input.degrade_all_on_fibre_failure {
                        material.e_nor *= degradation_factor;
                        material.g *= degradation_factor;
                        matrix_failed[index] = true;
                    } else {
                        // Keeps nue21 as it is. Otherwise 1 - nue12 nue21, and
                        // with it the stiffness, would become negative.
                        material.nue12 *= degradation_factor;
                    }
                    false
                }
            }
            FailureType::GeneralMaterialFailure => {
                if fibre_failed[index] || matrix_failed[index] {
                    true
                } else {
                    material.e_par *= degradation_factor;
                    material.e_nor *= degradation_factor;
                    material.g *= degradation_factor;
                    matrix_failed[index] = true;
                    fibre_failed[index] = true;
                    false
                }
            }
            // No load in any evaluated direction: nothing fails, nothing is
            // degraded, and the loop simply runs out its iteration budget -
            // exactly as the original does.
            FailureType::Undamaged => false,
        };

        if exhausted {
            break;
        }

        // The strain-based reserve factor is taken once, in the first
        // iteration whose laminate actually carries the load.
        if first_epsilon.is_none() && minimal >= 1.0 {
            let reserve_factor = match &parts {
                Some(parts) => parts.strain_reserve_factor(&clt, input.epsilon_crit),
                None => {
                    let max_abs_strain = layer_results
                        .iter()
                        .map(|r| r.sss_upper.strain[0].abs().max(r.sss_lower.strain[0].abs()))
                        .fold(f64::MIN, f64::max);
                    input.epsilon_crit / max_abs_strain
                }
            };
            first_epsilon = Some(LastPlyFailureEvent { reserve_factor, iteration });
        }

        // A step without a factor (NaN) has none to offer here either.
        if !minimal.is_nan() && exceedance_factor.is_none_or(|e| minimal > e.reserve_factor) {
            exceedance_factor = Some(LastPlyFailureEvent {
                reserve_factor: minimal,
                iteration,
            });
        }

        let reported = minimal * j_a_applied;

        if first_matrix_failure.is_none() && failure_type == FailureType::MatrixFailure {
            first_matrix_failure = Some(LastPlyFailureEvent {
                reserve_factor: reported,
                iteration,
            });
        }
        if first_fibre_failure.is_none() && failure_type == FailureType::FiberFailure {
            first_fibre_failure = Some(LastPlyFailureEvent {
                reserve_factor: reported,
                iteration,
            });
            if first_matrix_failure.is_none() {
                fibre_before_matrix_failure = true;
            }
        }

        iterations.push(LastPlyFailureIteration {
            layer_number: layer_results[index].layer_number,
            layer_results,
            matrix_failed: matrix_failed.clone(),
            fibre_failed: fibre_failed.clone(),
            reserve_factor: reported,
            failure_name,
            failure_type,
            criterion_id,
        });

        // Which ply fails next is unknown without this one's factor.
        if minimal.is_nan() {
            break;
        }
    }

    Ok(LastPlyFailureResult {
        iterations,
        first_fibre_failure,
        first_matrix_failure,
        first_epsilon,
        exceedance_factor,
        fibre_before_matrix_failure,
    })
}

/// Id of the private material belonging to expanded ply `index`.
fn material_id(index: usize) -> String {
    format!("lpf-{index}")
}

/// Builds the throwaway laminate the degradation runs on: the fully expanded
/// stacking sequence as plain (non-symmetric, non-inverted) layers, each with
/// a material of its own so that degrading one ply does not degrade the others
/// that happen to share its material.
///
/// The copies are complete, criterion parameters and expansion coefficients
/// included, and keep the laminate's offset.
fn expand(
    laminate: &Laminate,
    materials: &HashMap<String, Material>,
) -> Result<(Laminate, HashMap<String, Material>), LastPlyFailureError> {
    let resolved = laminate.all_layers();
    if resolved.is_empty() {
        return Err(LastPlyFailureError::NoLayers);
    }

    let mut working = Laminate::new("lpf", "");
    working.offset = laminate.offset;
    let mut working_materials = HashMap::with_capacity(resolved.len());

    for (index, ply) in resolved.iter().enumerate() {
        let source = materials
            .get(ply.material_id)
            .ok_or_else(|| LaminateError::MissingMaterial(ply.material_id.to_string()))
            .map_err(LastPlyFailureError::Laminate)?;

        let id = material_id(index);
        let material = Material { id: id.clone(), micro: None, ..source.clone() };
        working_materials.insert(id.clone(), material);

        let mut layer = Layer::new("", "", id, ply.angle, ply.thickness);
        layer.criterion_id = ply.criterion_id.map(str::to_string);
        layer.extra_criteria = ply.extra_criteria.to_vec();
        working.layers.push(layer);
    }

    Ok((working, working_materials))
}

/// The smallest reserve factor over all plies and both ply surfaces, and the
/// index of the ply carrying it. Ties keep the ply found first, and the lower
/// surface wins over the upper one at equal value; both matter because the
/// choice decides which ply gets degraded next. A factor that could not be
/// determined (NaN) takes precedence over every number.
///
/// Also returns the id of the criterion behind that reserve factor - with
/// several criteria per ply, the surface's own governing one.
fn governing_reserve_factor(
    results: &[LayerResult],
) -> (&crate::failure::ReserveFactor, usize, &str) {
    let mut governing = &results[0].rr_lower;
    let mut criterion = results[0].governing_lower.as_str();
    let mut index = 0;
    for (i, result) in results.iter().enumerate() {
        if fails_before(result.rr_lower.minimal_reserve_factor, governing.minimal_reserve_factor) {
            governing = &result.rr_lower;
            criterion = &result.governing_lower;
            index = i;
        }
        if fails_before(result.rr_upper.minimal_reserve_factor, governing.minimal_reserve_factor) {
            governing = &result.rr_upper;
            criterion = &result.governing_upper;
            index = i;
        }
    }
    (governing, index, criterion)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::default_additional_values;
    use crate::failure::{default_criterion_registry, MAX_STRESS_ID, TSAI_WU_ID};

    fn material() -> Material {
        let mut m = Material::new("mat", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 50.0;
        m.set_r_nor_com(150.0);
        m.set_r_shear(70.0);
        m.additional_values = default_additional_values();
        m
    }

    fn materials() -> HashMap<String, Material> {
        HashMap::from([("mat".to_string(), material())])
    }

    /// A cross-ply laminate, each ply 0.25 mm thick.
    fn cross_ply(angles: &[f64]) -> Laminate {
        let mut laminate = Laminate::new("lam", "cross ply");
        for (i, angle) in angles.iter().enumerate() {
            let mut layer = Layer::new(format!("l{i}"), "", "mat", *angle, 0.25);
            layer.criterion_id = Some(MAX_STRESS_ID.to_string());
            laminate.layers.push(layer);
        }
        laminate
    }

    fn run(laminate: &Laminate, input: &LastPlyFailureInput) -> LastPlyFailureResult {
        calculate(
            laminate,
            &materials(),
            &default_criterion_registry(),
            input,
        )
        .expect("the laminate is analysable")
    }

    fn tension(n_x: f64) -> LastPlyFailureInput {
        LastPlyFailureInput {
            loads: Loads {
                n_x,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn transverse_plies_crack_before_the_load_carrying_ones_fail() {
        let result = run(&cross_ply(&[0.0, 90.0, 90.0, 0.0]), &tension(200.0));

        let matrix = result
            .first_matrix_failure
            .expect("a cross-ply under tension cracks its 90 deg plies");
        let fibre = result
            .first_fibre_failure
            .expect("and eventually breaks the 0 deg fibres");

        assert!(
            matrix.reserve_factor < fibre.reserve_factor,
            "matrix failure at {} should precede fibre failure at {}",
            matrix.reserve_factor,
            fibre.reserve_factor
        );
        assert!(matrix.iteration < fibre.iteration);
        assert!(!result.fibre_before_matrix_failure);

        // The 90 deg plies are the ones that crack.
        let cracked = &result.iterations[matrix.iteration];
        assert!(cracked.layer_number == 2 || cracked.layer_number == 3);
    }

    /// The whole point of the analysis: the laminate carries more than the
    /// load at which its first ply fails.
    #[test]
    fn the_laminate_outlives_its_first_failed_ply() {
        let result = run(&cross_ply(&[0.0, 90.0, 90.0, 0.0]), &tension(200.0));

        let first = result.iterations[0].reserve_factor;
        let last = result
            .exceedance_factor
            .expect("at least one iteration ran")
            .reserve_factor;
        assert!(
            last > first,
            "EF_LPF {last} should exceed the first-ply reserve factor {first}"
        );
    }

    #[test]
    fn every_ply_can_fail_at_most_once_per_mode() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let result = run(&laminate, &tension(200.0));

        assert!(result.iterations.len() <= 2 * laminate.layers.len());
        for iteration in &result.iterations {
            assert_eq!(iteration.matrix_failed.len(), laminate.layers.len());
            assert_eq!(iteration.fibre_failed.len(), laminate.layers.len());
        }

        // Degradation never un-fails a ply.
        for pair in result.iterations.windows(2) {
            for i in 0..laminate.layers.len() {
                assert!(!(pair[0].matrix_failed[i] && !pair[1].matrix_failed[i]));
                assert!(!(pair[0].fibre_failed[i] && !pair[1].fibre_failed[i]));
            }
        }
    }

    /// `degrade_all_on_fibre_failure` is what decides whether a broken ply
    /// keeps any transverse stiffness at all, so the two settings must not
    /// produce the same degradation path.
    #[test]
    fn degrading_everything_on_fibre_failure_changes_the_path() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);

        let mut input = tension(200.0);
        input.degrade_all_on_fibre_failure = true;
        let all = run(&laminate, &input);
        input.degrade_all_on_fibre_failure = false;
        let fibre_only = run(&laminate, &input);

        let first_fibre = all
            .first_fibre_failure
            .expect("fibre failure is reached")
            .iteration;
        assert_eq!(
            all.iterations[first_fibre].fibre_failed,
            fibre_only.iterations[first_fibre].fibre_failed,
            "the fibre failure itself is the same either way"
        );
        assert_ne!(
            all.iterations[first_fibre].matrix_failed,
            fibre_only.iterations[first_fibre].matrix_failed,
            "but only degrade_all_on_fibre_failure takes the matrix down with it"
        );
    }

    /// j_a is a knock-down on the reported inter-fibre reserve factor only -
    /// it must not change which ply fails when.
    #[test]
    fn j_a_scales_the_matrix_reserve_factor_without_moving_it() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);

        let plain = run(&laminate, &tension(200.0));
        let mut knocked = tension(200.0);
        knocked.j_a = 0.5;
        let knocked = run(&laminate, &knocked);

        let a = plain.first_matrix_failure.expect("cracks");
        let b = knocked.first_matrix_failure.expect("cracks");
        assert_eq!(a.iteration, b.iteration);
        assert!((b.reserve_factor - 0.5 * a.reserve_factor).abs() < 1e-12);
        assert_eq!(
            plain.exceedance_factor.map(|e| e.iteration),
            knocked.exceedance_factor.map(|e| e.iteration),
            "j_a does not move EF_LPF"
        );
    }

    /// Halving the load doubles every reserve factor: the analysis is linear
    /// in the applied load, one degradation step at a time.
    #[test]
    fn reserve_factors_scale_inversely_with_the_load() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let full = run(&laminate, &tension(200.0));
        let half = run(&laminate, &tension(100.0));

        assert_eq!(full.iterations.len(), half.iterations.len());
        for (a, b) in full.iterations.iter().zip(&half.iterations) {
            assert_eq!(a.layer_number, b.layer_number);
            assert!((2.0 * a.reserve_factor - b.reserve_factor).abs() < 1e-9 * b.reserve_factor);
        }
    }

    #[test]
    fn the_strain_reserve_factor_follows_epsilon_crit() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);

        let mut input = tension(200.0);
        input.epsilon_crit = 0.003;
        let a = run(&laminate, &input).first_epsilon.expect("load is carried");
        input.epsilon_crit = 0.006;
        let b = run(&laminate, &input).first_epsilon.expect("load is carried");

        assert_eq!(a.iteration, b.iteration);
        assert!((2.0 * a.reserve_factor - b.reserve_factor).abs() < 1e-9 * b.reserve_factor);
    }

    /// A symmetric laminate is analysed as its expanded stack, so its ply
    /// numbering - and therefore the reported layer of failure - covers all
    /// mirrored plies, not just the stored half.
    #[test]
    fn a_symmetric_laminate_is_degraded_on_its_expanded_stack() {
        let mut laminate = cross_ply(&[0.0, 90.0]);
        laminate.symmetric = true;
        let result = run(&laminate, &tension(200.0));

        for iteration in &result.iterations {
            assert_eq!(iteration.matrix_failed.len(), 4);
            assert!(iteration.layer_number >= 1 && iteration.layer_number <= 4);
        }
    }

    #[test]
    fn an_empty_laminate_is_reported_rather_than_analysed() {
        let laminate = Laminate::new("lam", "empty");
        let error = calculate(
            &laminate,
            &materials(),
            &default_criterion_registry(),
            &tension(200.0),
        )
        .expect_err("there is nothing to degrade");
        assert_eq!(error, LastPlyFailureError::NoLayers);
    }

    #[test]
    fn a_missing_material_is_reported_rather_than_panicking() {
        let mut laminate = cross_ply(&[0.0]);
        laminate.layers[0].material_id = "nope".to_string();
        let error = calculate(
            &laminate,
            &materials(),
            &default_criterion_registry(),
            &tension(200.0),
        )
        .expect_err("the material is not in the catalog");
        assert_eq!(error, LastPlyFailureError::Laminate(LaminateError::MissingMaterial("nope".into())));
    }

    /// The criteria see the material the user described, not a copy with the
    /// default parameters.
    #[test]
    fn the_materials_own_criterion_parameters_reach_the_criterion() {
        let mut laminate = cross_ply(&[10.0, 80.0, 80.0, 10.0]);
        for layer in &mut laminate.layers {
            layer.criterion_id = Some(crate::failure::PUCK_ID.to_string());
        }
        let mut exotic = material();
        exotic.additional_values.insert(crate::failure::PSPD.to_string(), 0.9);
        exotic.additional_values.insert(crate::failure::PSPZ.to_string(), 0.1);
        let exotic = HashMap::from([("mat".to_string(), exotic)]);

        let registry = default_criterion_registry();
        let input = tension(200.0);
        let default = calculate(&laminate, &materials(), &registry, &input).unwrap();
        let result = calculate(&laminate, &exotic, &registry, &input).unwrap();
        assert_ne!(default.first_matrix_failure, result.first_matrix_failure);
        // And it starts from what the ordinary analysis says.
        assert!((first_ply(&laminate, &exotic, &input.loads) - result.iterations[0].reserve_factor).abs() < 1e-12);
    }

    /// Smallest reserve factor of the ordinary ply-by-ply analysis.
    fn first_ply(laminate: &Laminate, materials: &HashMap<String, Material>, loads: &Loads) -> f64 {
        let clt = CltLaminate::new(laminate, materials).unwrap();
        let (mut loads, mut strains) = (*loads, Strains::default());
        determine_values(&clt, &mut loads, &mut strains, &[false; 6]);
        let registry = default_criterion_registry();
        crate::clt::get_layer_results(&clt, &loads, &strains, materials, &registry)
            .unwrap()
            .iter()
            .flat_map(|r| [r.rr_lower.minimal_reserve_factor, r.rr_upper.minimal_reserve_factor])
            .fold(f64::INFINITY, f64::min)
    }

    /// Temperature and moisture act, and with `keep_hygrothermal_constant`
    /// the factor refers to what is left.
    #[test]
    fn hygrothermal_loads_act_and_can_be_held_constant() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let mut hot = material();
        hot.alpha_t_par = 1.0e-6;
        hot.alpha_t_nor = 3.0e-5;
        let hot = HashMap::from([("mat".to_string(), hot)]);
        let registry = default_criterion_registry();

        let cold = calculate(&laminate, &hot, &registry, &tension(200.0)).unwrap();
        let mut input = tension(200.0);
        input.loads.delta_t = -50.0;
        let scaled = calculate(&laminate, &hot, &registry, &input).unwrap();
        assert!(scaled.iterations[0].reserve_factor < cold.iterations[0].reserve_factor);
        assert!((first_ply(&laminate, &hot, &input.loads) - scaled.iterations[0].reserve_factor).abs() < 1e-12);

        input.keep_hygrothermal_constant = true;
        let kept = calculate(&laminate, &hot, &registry, &input).unwrap();
        let factor = kept.iterations[0].reserve_factor;
        assert!(factor < cold.iterations[0].reserve_factor && factor != scaled.iterations[0].reserve_factor);
        // The mechanical load times the factor, with the temperature as it is,
        // just fails.
        let limit = Loads { n_x: 200.0 * factor, delta_t: -50.0, ..Default::default() };
        assert!((first_ply(&laminate, &hot, &limit) - 1.0).abs() < 1e-12);
    }

    /// The reference plane the user chose stays: an eccentric load bends.
    #[test]
    fn the_offset_of_the_laminate_is_kept() {
        let mut laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let centred = run(&laminate, &tension(200.0));
        laminate.offset = 0.5;
        let eccentric = run(&laminate, &tension(200.0));
        assert!(eccentric.iterations[0].reserve_factor < 0.8 * centred.iterations[0].reserve_factor);
        let expected = first_ply(&laminate, &materials(), &tension(200.0).loads);
        assert!((eccentric.iterations[0].reserve_factor - expected).abs() < 1e-12);
    }

    /// Fibre failure alone used to leave nue12 as it was; `1 - nue12 nue21`
    /// became negative and with it the stiffness, and strains and factors came
    /// out with the wrong sign.
    #[test]
    fn a_broken_fibre_leaves_a_positive_stiffness() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let mut input = tension(200.0);
        input.degrade_all_on_fibre_failure = false;
        input.degradation_factor = 1.0e-4;
        let result = run(&laminate, &input);
        assert!(result.first_fibre_failure.is_some());
        for step in &result.iterations {
            for ply in &step.layer_results {
                let global = ply.sss_upper_global;
                assert!(global.strain[0] > 0.0, "tension must lengthen: {:?}", global.strain);
            }
        }
    }

    /// Without a strength nobody knows which ply fails next. The step says so
    /// instead of passing over the ply.
    #[test]
    fn a_missing_strength_ends_the_analysis_visibly() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let mut bare = material();
        bare.r_nor_ten = 0.0;
        let bare = HashMap::from([("mat".to_string(), bare)]);
        let result = calculate(&laminate, &bare, &default_criterion_registry(), &tension(200.0)).unwrap();
        assert_eq!(result.iterations.len(), 1);
        assert!(result.iterations[0].reserve_factor.is_nan());
        assert!(result.iterations[0].layer_results[0].rr_lower.note.is_some());
        assert!(result.first_matrix_failure.is_none() && result.first_fibre_failure.is_none());
    }

    // ----- several criteria per ply -------------------------------------

    /// One ply at `angle`, 1 mm thick, checked by `criteria` (primary first).
    fn single_ply(angle: f64, criteria: &[&str]) -> Laminate {
        let mut laminate = Laminate::new("lam", "single ply");
        let mut layer = Layer::new("l0", "", "mat", angle, 1.0);
        layer.criterion_id = Some(criteria[0].to_string());
        layer.extra_criteria = criteria[1..].iter().map(|c| c.to_string()).collect();
        laminate.layers.push(layer);
        laminate
    }

    /// The two-criterion example, worked by hand.
    ///
    /// One 10 deg ply, t = 1 mm, under N_x = 100 N/mm. A single ply under a
    /// pure membrane load carries it as a uniform stress whatever its
    /// stiffness, so sigma_x = N_x / t = 100 MPa, sigma_y = tau_xy = 0, and
    /// in the ply axes (c = cos 10 deg, s = sin 10 deg):
    ///
    ///   sigma_1 = 100 c^2  = 96.985,  sigma_2 = 100 s^2 = 3.015,
    ///   |tau_12| = 100 s c = 17.101   (MPa)
    ///
    /// Max stress (strengths 2000/1200/50/150/70):
    ///   fibre 2000 / 96.985 = 20.62, transverse 50 / 3.015 = 16.58,
    ///   shear 70 / 17.101 = 4.093   -> RF 4.093, MatrixFailure (shear)
    ///
    /// Tsai-Wu (F12* = -0.5, the default):
    ///   F1 = 1/2000 - 1/1200, F2 = 1/50 - 1/150, F11 = 1/(2000*1200),
    ///   F22 = 1/(50*150), F12 = -0.5 sqrt(F11 F22), F66 = 1/70^2
    ///   q = F11 s1^2 + 2 F12 s1 s2 + F22 s2^2 + F66 t^2 = 0.06263
    ///   l = F1 s1 + F2 s2 = 0.007877
    ///   RF = (sqrt(l^2 + 4 q) - l) / (2 q) = 3.933, a general material failure
    ///
    /// So with [max_stress, tsai_wu] the extra criterion governs (3.933 <
    /// 4.093) and the ply is degraded as a whole: fibre and matrix flags set,
    /// j_a not applied. The next step sees the same stresses, Tsai-Wu again
    /// says failure, the ply already failed, and the analysis ends after one
    /// iteration.
    /// With max stress alone the same ply is a MATRIX failure at 4.093 with
    /// j_a applied - the path the original would take.
    #[test]
    fn two_criteria_by_hand_the_governing_one_decides_the_degradation() {
        let (s, c) = 10.0f64.to_radians().sin_cos();
        let (s1, s2, t12) = (100.0 * c * c, 100.0 * s * s, 100.0 * s * c);

        let rf_max_stress = (2000.0 / s1).min(50.0 / s2).min(70.0 / t12);
        let f1 = 1.0 / 2000.0 - 1.0 / 1200.0;
        let f2 = 1.0 / 50.0 - 1.0 / 150.0;
        let f11: f64 = 1.0 / (2000.0 * 1200.0);
        let f22 = 1.0 / (50.0 * 150.0);
        let f12 = -0.5 * (f11 * f22).sqrt();
        let f66 = 1.0 / (70.0 * 70.0);
        let q = f11 * s1 * s1 + 2.0 * f12 * s1 * s2 + f22 * s2 * s2 + f66 * t12 * t12;
        let l = f1 * s1 + f2 * s2;
        let rf_tsai_wu = ((l * l + 4.0 * q).sqrt() - l) / (2.0 * q);

        // The hand numbers quoted in the doc comment.
        assert!((rf_max_stress - 4.0933).abs() < 1e-4, "{rf_max_stress}");
        assert!((rf_tsai_wu - 3.9334).abs() < 1e-4, "{rf_tsai_wu}");

        let mut input = tension(100.0);
        input.j_a = 0.8;
        let close = |a: f64, b: f64| (a - b).abs() < 1e-10 * b.abs();

        // Max stress alone: a shear matrix failure, knocked down by j_a.
        let alone = run(&single_ply(10.0, &[MAX_STRESS_ID]), &input);
        assert_eq!(alone.iterations.len(), 1);
        let step = &alone.iterations[0];
        assert_eq!(step.failure_type, FailureType::MatrixFailure);
        assert_eq!(step.failure_name, "MatrixFailureShear");
        assert_eq!(step.criterion_id, MAX_STRESS_ID);
        assert!(close(step.reserve_factor, 0.8 * rf_max_stress), "{}", step.reserve_factor);
        assert_eq!((step.matrix_failed[0], step.fibre_failed[0]), (true, false));
        assert!(alone.first_fibre_failure.is_none());

        // With Tsai-Wu as extra criterion: Tsai-Wu governs, general failure.
        let listed = run(&single_ply(10.0, &[MAX_STRESS_ID, TSAI_WU_ID]), &input);
        assert_eq!(listed.iterations.len(), 1);
        let step = &listed.iterations[0];
        assert_eq!(step.failure_type, FailureType::GeneralMaterialFailure);
        assert_eq!(step.criterion_id, TSAI_WU_ID);
        assert!(close(step.reserve_factor, rf_tsai_wu), "{}", step.reserve_factor);
        assert_eq!((step.matrix_failed[0], step.fibre_failed[0]), (true, true));
        assert!(listed.first_matrix_failure.is_none());
        assert!(listed.first_fibre_failure.is_none());
        assert!(!listed.fibre_before_matrix_failure);
        assert!(close(listed.exceedance_factor.unwrap().reserve_factor, rf_tsai_wu));

        // The layer results of the step carry both criteria, primary first.
        let by = &step.layer_results[0].by_criterion;
        let ids: Vec<&str> = by.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, [MAX_STRESS_ID, TSAI_WU_ID]);
        assert!(close(by[0].rr_lower.minimal_reserve_factor, rf_max_stress));
        assert!(close(by[1].rr_lower.minimal_reserve_factor, rf_tsai_wu));
    }

    /// Listing the primary criterion once more reproduces the one-criterion
    /// analysis exactly - the repeat is dropped, not evaluated again.
    #[test]
    fn repeating_the_primary_criterion_is_the_original_analysis() {
        let laminate = cross_ply(&[0.0, 90.0, 90.0, 0.0]);
        let single = run(&laminate, &tension(200.0));

        let mut repeated = laminate.clone();
        for layer in &mut repeated.layers {
            layer.extra_criteria = vec![MAX_STRESS_ID.to_string()];
        }
        let repeated = run(&repeated, &tension(200.0));
        assert_eq!(single.iterations.len(), repeated.iterations.len());
        for (a, b) in single.iterations.iter().zip(&repeated.iterations) {
            assert_eq!(a.reserve_factor.to_bits(), b.reserve_factor.to_bits());
            assert_eq!(a.layer_number, b.layer_number);
            assert_eq!(a.failure_type, b.failure_type);
            assert_eq!(a.layer_results, b.layer_results);
        }
        assert_eq!(single.exceedance_factor, repeated.exceedance_factor);
        assert_eq!(single.first_matrix_failure, repeated.first_matrix_failure);
        assert_eq!(single.first_fibre_failure, repeated.first_fibre_failure);
    }

    /// Property check over a spread of stacks, loads and criterion pairs:
    /// every step's reserve factor is the minimum over all plies, surfaces
    /// and criteria at that step - so never above any single criterion - the
    /// degradation follows that minimum's failure type, and the loop ends
    /// within its bound of two failures per ply.
    #[test]
    fn with_several_criteria_every_step_takes_the_minimum_and_the_loop_ends() {
        use crate::failure::{HASHIN_ID, MAX_STRAIN_ID, PUCK_ID, TSAI_HILL_ID};
        let pairs: [[&str; 2]; 5] = [
            [MAX_STRESS_ID, TSAI_WU_ID],
            [TSAI_WU_ID, MAX_STRESS_ID],
            [PUCK_ID, HASHIN_ID],
            [HASHIN_ID, TSAI_HILL_ID],
            [MAX_STRAIN_ID, PUCK_ID],
        ];
        let stacks: [&[f64]; 4] = [
            &[0.0, 90.0, 90.0, 0.0],
            &[0.0, 45.0, -45.0, 90.0, 90.0, -45.0, 45.0, 0.0],
            &[30.0, -30.0, -30.0, 30.0],
            &[0.0, 15.0, 90.0],
        ];
        let loads = [
            Loads { n_x: 200.0, ..Default::default() },
            Loads { n_x: -150.0, n_y: 60.0, ..Default::default() },
            Loads { n_xy: 80.0, n_y: -40.0, ..Default::default() },
            Loads { n_x: 120.0, m_x: 5.0, ..Default::default() },
        ];
        let mut checked = 0;
        for criteria in pairs {
            for angles in stacks {
                for load in loads {
                    let mut laminate = cross_ply(angles);
                    for layer in &mut laminate.layers {
                        layer.criterion_id = Some(criteria[0].to_string());
                        layer.extra_criteria = vec![criteria[1].to_string()];
                    }
                    let input = LastPlyFailureInput { loads: load, j_a: 0.7, ..Default::default() };
                    let result = run(&laminate, &input);
                    let plies = laminate.layers.len();
                    assert!(result.iterations.len() <= 2 * plies);

                    for step in &result.iterations {
                        let mut minimum = f64::INFINITY;
                        for ply in &step.layer_results {
                            assert_eq!(ply.by_criterion.len(), 2);
                            for rf in &ply.by_criterion {
                                for surface in [&rf.rr_lower, &rf.rr_upper] {
                                    minimum = minimum.min(surface.minimal_reserve_factor);
                                }
                            }
                            // Each surface's governing value is its smaller one.
                            let lower_min = ply
                                .by_criterion
                                .iter()
                                .map(|b| b.rr_lower.minimal_reserve_factor)
                                .fold(f64::INFINITY, f64::min);
                            assert_eq!(ply.rr_lower.minimal_reserve_factor.to_bits(), lower_min.to_bits());
                        }
                        let raw = if step.failure_type == FailureType::MatrixFailure {
                            step.reserve_factor / 0.7
                        } else {
                            step.reserve_factor
                        };
                        assert!(
                            (raw - minimum).abs() <= 1.1 * TIE_TOLERANCE * minimum.abs(),
                            "{criteria:?} {angles:?}: step RF {raw} vs minimum {minimum}"
                        );
                        // The degraded mode is the one of a criterion that
                        // reaches the minimum on the degraded ply, ties included.
                        let degraded = &step.layer_results[step.layer_number - 1];
                        let reaches = degraded
                            .by_criterion
                            .iter()
                            .flat_map(|b| [(&b.id, &b.rr_lower), (&b.id, &b.rr_upper)])
                            .any(|(id, r)| {
                                (r.minimal_reserve_factor - minimum).abs() <= 1.1 * TIE_TOLERANCE * minimum
                                    && r.failure_type == step.failure_type
                                    && *id == step.criterion_id
                            });
                        assert!(reaches, "{criteria:?} {angles:?}: {:?} by {}", step.failure_type, step.criterion_id);
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 40, "only {checked} steps checked");
    }
}
