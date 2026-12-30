//! The failure surface of a whole LAMINATE, in load space.
//!
//! Reference: eLamX2/LaminateFailureBody/src/de/elamx/laminatfailurebody/PlyFailureCriterion.java
//!
//! The material failure body in `envelope` answers "which stress states does
//! this criterion call failure, for one ply". This answers the question a
//! designer actually has: **which load flows can this stacking sequence
//! carry?** The surface lives in (n_x, n_y, n_xy), and every point on it is a
//! load the laminate fails at.
//!
//! Two failure definitions, as in the original:
//!
//! - `FirstPly` stops at the first ply to fail, in any mode. Conservative, and
//!   the surface a certification case is usually argued against. The criteria
//!   count with their load levels, as in the plies' reserve factors.
//! - `Final` keeps going: a ply that fails between the fibres has its
//!   transverse and shear stiffness set to zero, the laminate is reassembled
//!   without it, and the load is pushed further. It stops at the first failure
//!   that is not between the fibres, when every ply has failed between them,
//!   or when what is left has no stiffness to speak of. The reported load is
//!   the largest the laminate carried anywhere along that path. Damage comes
//!   about under the actual load, so there are no load levels here.
//!
//! The degradation is a hard zero here, not the small factor
//! `clt::last_ply_failure` uses - two modules of the original, two conventions,
//! and this one follows its own.
//!
//! The surface may be open: a direction in which no ply ever fails has no
//! point, see [`LaminateEnvelopePoint`].
//!
//! ## In parts
//!
//! The directions are independent of each other. [`laminate_envelope_rows`]
//! computes any range of rows by itself, so several workers can share a
//! surface or one can show it growing, and [`assemble_laminate_envelope`]
//! makes the whole out of the rows. The numbers are those of
//! [`laminate_envelope`] in one go.

use std::collections::HashMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::clt::{CltLaminate, CltLayer, LaminateError};
use crate::failure::{Criterion, FailureType, LayerContext, Parameters, ReserveFactorNote, Verdict};
use crate::mathtools;
use crate::model::{Laminate, Material, StressStrainState};

/// Which failure the surface is drawn for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(rename_all = "snake_case")]
pub enum LaminateFailureKind {
    /// The first ply to fail, in any mode.
    FirstPly,
    /// The last one: inter-fibre failures degrade and the load goes on.
    Final,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LaminateEnvelopeInput {
    pub kind: LaminateFailureKind,
    /// Steps around the two sweep angles. The Java uses 200 each, which is
    /// 40 401 directions and, for a sixteen-ply stack, over a million
    /// criterion evaluations - fine for a desktop thread, not for a browser
    /// that recomputes on a keystroke. The caller picks.
    ///
    /// Rounded up to a multiple of four, so that the axes lie on the grid.
    pub alpha_steps: usize,
    pub beta_steps: usize,
}

impl Default for LaminateEnvelopeInput {
    fn default() -> Self {
        LaminateEnvelopeInput {
            kind: LaminateFailureKind::FirstPly,
            alpha_steps: 60,
            beta_steps: 120,
        }
    }
}

/// One direction's result.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LaminateEnvelopePoint {
    /// The load flows the laminate fails at: [n_x, n_y, n_xy] in N/mm. `None`
    /// where the surface has no point: no load in this direction leads to
    /// failure.
    pub load: Option<[f64; 3]>,
    /// Stacking-order index of the ply that governed, `None` without a point.
    pub layer: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LaminateEnvelope {
    /// Rows over alpha (-pi/2 .. pi/2), columns over beta (0 .. 2 pi), so the
    /// grid closes on itself in the column direction and is a cap at each end
    /// of the row direction.
    pub points: Vec<Vec<LaminateEnvelopePoint>>,
    /// Largest absolute load component anywhere on the surface, in N/mm.
    pub peak: f64,
    /// Where the surface crosses each axis: n_x max/min, n_y max/min,
    /// n_xy max/min. The six numbers a reader wants without rotating anything.
    /// `None` where it is open.
    pub axis_intersections: [Option<f64>; 6],
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaminateEnvelopeError {
    NoLayers,
    /// The intact laminate has no stiffness matrix to calculate with.
    Laminate(LaminateError),
    MissingCriterion(String),
    /// Fewer than two steps in a direction leaves no surface to draw.
    ResolutionTooLow { alpha_steps: usize, beta_steps: usize },
    /// More than [`MAX_STEPS`] in a direction: each grid point is a
    /// degradation sequence of its own, so the cost grows with the product.
    ResolutionTooHigh { alpha_steps: usize, beta_steps: usize },
    /// The rows asked for are not in the grid, or not all of it is there.
    RowsOutOfRange { rows: usize },
    /// A criterion cannot answer for this ply (stacking-order index).
    NoReserveFactor { layer: usize, note: ReserveFactorNote },
    /// A criterion refused: a parameter is missing or out of range.
    Criterion(String),
    /// A ray was asked for through the origin, which has no direction.
    ZeroLoad,
}

impl std::fmt::Display for LaminateEnvelopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LaminateEnvelopeError::NoLayers => write!(f, "the laminate has no layers"),
            LaminateEnvelopeError::Laminate(e) => write!(f, "{e}"),
            LaminateEnvelopeError::MissingCriterion(id) => write!(f, "unknown criterion '{id}'"),
            LaminateEnvelopeError::ResolutionTooLow { alpha_steps, beta_steps } => write!(
                f,
                "alpha_steps={alpha_steps}, beta_steps={beta_steps}: both must be at least 2"
            ),
            LaminateEnvelopeError::ResolutionTooHigh { alpha_steps, beta_steps } => write!(
                f,
                "alpha_steps={alpha_steps}, beta_steps={beta_steps}: neither may exceed {MAX_STEPS}"
            ),
            LaminateEnvelopeError::RowsOutOfRange { rows } => {
                write!(f, "the surface has {rows} rows, and other ones were given or asked for")
            }
            LaminateEnvelopeError::NoReserveFactor { layer, note } => {
                write!(f, "no reserve factor for ply {}: {note}", layer + 1)
            }
            LaminateEnvelopeError::Criterion(message) => write!(f, "{message}"),
            LaminateEnvelopeError::ZeroLoad => write!(f, "the load is zero and has no direction"),
        }
    }
}

impl std::error::Error for LaminateEnvelopeError {}

/// The finest grid a direction may be swept at. The module's "fine" setting
/// is 80 x 160; this is four times that in beta.
pub const MAX_STEPS: usize = 720;

/// How close to the governing reserve factor a ply has to be to count as
/// failing in the same step. The Java's own tolerance.
const EPS: f64 = 1.0e-8;
/// Below this on the ABD diagonal the laminate has stopped being one.
const EPS_ZERO: f64 = 1.0e-14;
/// Load factors above this many times the laminate's axial stiffness count as
/// unbounded: rounding turns what should be infinite into something very large.
const UNBOUNDED: f64 = 1.0e6;

pub fn laminate_envelope(
    laminate: &Laminate,
    materials: &HashMap<String, Material>,
    criteria: &HashMap<String, Box<dyn Criterion>>,
    input: &LaminateEnvelopeInput,
) -> Result<LaminateEnvelope, LaminateEnvelopeError> {
    let rows = laminate_envelope_row_count(input)?;
    let points = laminate_envelope_rows(laminate, materials, criteria, input, 0..rows)?;
    assemble_laminate_envelope(points, input)
}

/// How many rows [`laminate_envelope_rows`] can be asked for.
pub fn laminate_envelope_row_count(input: &LaminateEnvelopeInput) -> Result<usize, LaminateEnvelopeError> {
    Ok(grid(input)?.0 + 1)
}

/// The steps in alpha and beta actually swept: divisible by four, so that the
/// axes are among the directions.
fn grid(input: &LaminateEnvelopeInput) -> Result<(usize, usize), LaminateEnvelopeError> {
    let &LaminateEnvelopeInput { alpha_steps, beta_steps, .. } = input;
    if alpha_steps < 2 || beta_steps < 2 {
        return Err(LaminateEnvelopeError::ResolutionTooLow { alpha_steps, beta_steps });
    }
    if alpha_steps > MAX_STEPS || beta_steps > MAX_STEPS {
        return Err(LaminateEnvelopeError::ResolutionTooHigh { alpha_steps, beta_steps });
    }
    Ok((alpha_steps.div_ceil(4) * 4, beta_steps.div_ceil(4) * 4))
}

/// Some rows of [`LaminateEnvelope::points`].
pub fn laminate_envelope_rows(
    laminate: &Laminate,
    materials: &HashMap<String, Material>,
    criteria: &HashMap<String, Box<dyn Criterion>>,
    input: &LaminateEnvelopeInput,
    rows: Range<usize>,
) -> Result<Vec<Vec<LaminateEnvelopePoint>>, LaminateEnvelopeError> {
    let (alpha_steps, beta_steps) = grid(input)?;
    if rows.end > alpha_steps + 1 {
        return Err(LaminateEnvelopeError::RowsOutOfRange { rows: alpha_steps + 1 });
    }
    let mut body = FailureBody::new(laminate, materials, criteria, input.kind)?;

    let alpha_start = -std::f64::consts::FRAC_PI_2;
    let d_alpha = std::f64::consts::PI / alpha_steps as f64;
    let d_beta = 2.0 * std::f64::consts::PI / beta_steps as f64;

    rows.map(|i| {
        let alpha = d_alpha * i as f64 + alpha_start;
        let (sin_alpha, cos_alpha) = alpha.sin_cos();
        (0..=beta_steps)
            .map(|j| {
                let beta = d_beta * j as f64;
                let direction = [sin_alpha, beta.sin() * cos_alpha, beta.cos() * cos_alpha];
                let reach = body.along(direction)?;
                Ok(LaminateEnvelopePoint { load: reach.load(direction), layer: reach.layer })
            })
            .collect()
    })
    .collect()
}

/// The surface from all its rows, in order.
pub fn assemble_laminate_envelope(
    points: Vec<Vec<LaminateEnvelopePoint>>,
    input: &LaminateEnvelopeInput,
) -> Result<LaminateEnvelope, LaminateEnvelopeError> {
    let (a, b) = grid(input)?;
    if points.len() != a + 1 || points.iter().any(|row| row.len() != b + 1) {
        return Err(LaminateEnvelopeError::RowsOutOfRange { rows: a + 1 });
    }
    let peak = points
        .iter()
        .flatten()
        .filter_map(|point| point.load)
        .flatten()
        .fold(0.0_f64, |peak, value| peak.max(value.abs()));

    // The six axis crossings, at the grid positions the original reads them
    // from: alpha = +/- pi/2 point along n_x, and the beta quarters at
    // alpha = 0 along n_y and n_xy.
    let crossing = |i: usize, j: usize, component: usize| points[i][j].load.map(|load| load[component]);
    let axis_intersections = [
        crossing(a, 0, 0),
        crossing(0, 0, 0),
        crossing(a / 2, b / 4, 1),
        crossing(a / 2, 3 * b / 4, 1),
        crossing(a / 2, 0, 2),
        crossing(a / 2, b / 2, 2),
    ];

    Ok(LaminateEnvelope { points, peak, axis_intersections })
}

/// One load case on the failure surface (F2.4): how far its in-plane load
/// can be scaled before the laminate fails, and where the ray from the origin
/// through the load meets the surface.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LaminateEnvelopeRay {
    /// The load factor: `failure_load = rf * load`. For `FirstPly` it is the
    /// laminate's smallest ply reserve factor under that load; for `Final`
    /// the largest load factor reached along the degradation path. Infinite
    /// (`null` in JSON) where the ray never meets the surface.
    pub rf: f64,
    /// The point on the surface, [n_x, n_y, n_xy] in N/mm, if there is one.
    pub failure_load: Option<[f64; 3]>,
    /// Stacking-order index of the ply that governed, as in
    /// [`LaminateEnvelopePoint::layer`].
    pub layer: Option<usize>,
    /// How that ply failed at the reported point.
    pub failure_type: FailureType,
}

/// The ray through one in-plane load: the same search a grid point of
/// [`laminate_envelope`] runs, in the load's own direction instead of a grid
/// direction, so the marker and the surface drawn around it agree.
///
/// `load` is [n_x, n_y, n_xy]. A zero load has no direction and is reported
/// as `ZeroLoad`; the surface lives in the membrane space only, so moments or
/// prescribed strains are the caller's to refuse (see the module
/// documentation).
pub fn laminate_rf_along(
    laminate: &Laminate,
    materials: &HashMap<String, Material>,
    criteria: &HashMap<String, Box<dyn Criterion>>,
    kind: LaminateFailureKind,
    load: [f64; 3],
) -> Result<LaminateEnvelopeRay, LaminateEnvelopeError> {
    if load.iter().all(|v| *v == 0.0) {
        return Err(LaminateEnvelopeError::ZeroLoad);
    }
    let reach = FailureBody::new(laminate, materials, criteria, kind)?.along(load)?;
    Ok(LaminateEnvelopeRay {
        rf: reach.factor,
        failure_load: reach.load(load),
        layer: reach.layer,
        failure_type: reach.failure_type,
    })
}

/// How far one direction reaches: the factor on the direction vector and which
/// ply governed how. No ply means no point on the surface; the factor is
/// infinite then.
struct Reach {
    factor: f64,
    layer: Option<usize>,
    failure_type: FailureType,
}

impl Reach {
    fn none(factor: f64) -> Self {
        Reach { factor, layer: None, failure_type: FailureType::Undamaged }
    }

    fn load(&self, direction: [f64; 3]) -> Option<[f64; 3]> {
        self.layer.map(|_| direction.map(|component| self.factor * component))
    }
}

/// One ply in one condition.
struct PlyState {
    material: Material,
    q_local: [[f64; 3]; 3],
    q_global: [[f64; 3]; 3],
}

impl PlyState {
    fn new(angle_deg: f64, thickness: f64, material: Material) -> Self {
        let layer = CltLayer::new(angle_deg, thickness, &material, None);
        let array = |m: &mathtools::Matrix| std::array::from_fn(|i| std::array::from_fn(|j| m[i][j]));
        PlyState {
            q_local: array(layer.q_matrix_local()),
            q_global: array(&layer.q_matrix_global()),
            material,
        }
    }
}

/// One ply with everything about it that does not depend on the direction.
/// The embedding and the position are those in the original stack, offset
/// included.
struct Ply<'a> {
    intact: PlyState,
    /// After failure between the fibres.
    matrix_failed: PlyState,
    /// Each with its load level.
    criteria: Vec<(&'a dyn Criterion, Parameters, f64)>,
    context: LayerContext,
    transform: [[f64; 3]; 3],
    thickness: f64,
    zm: f64,
}

impl Ply<'_> {
    /// The smaller reserve factor of the two ply surfaces, NaN if either is.
    fn verdict(&self, state: &PlyState, strains: &[f64; 6]) -> Result<Verdict, LaminateEnvelopeError> {
        let mut worst = Verdict::UNDAMAGED;
        for z in [self.zm + self.thickness / 2.0, self.zm - self.thickness / 2.0] {
            let global: [f64; 3] = std::array::from_fn(|i| strains[i] + z * strains[i + 3]);
            let strain = multiply(&self.transform, &global);
            let local = StressStrainState { stress: multiply(&state.q_local, &strain), strain };
            for (criterion, parameters, level) in &self.criteria {
                let mut verdict = criterion
                    .evaluate_stable(&state.material, parameters, Some(&self.context), &local)
                    .map_err(|e| LaminateEnvelopeError::Criterion(e.to_string()))?;
                verdict.factor /= level;
                if super::is_more_critical(verdict.factor, worst.factor) {
                    worst = verdict;
                }
            }
        }
        Ok(worst)
    }
}

fn multiply(matrix: &[[f64; 3]; 3], vector: &[f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| {
        let mut sum = 0.0;
        for j in 0..3 {
            sum += matrix[i][j] * vector[j];
        }
        sum
    })
}

/// The laminate with some plies failed between the fibres.
#[derive(Clone, Copy)]
struct Stiffness {
    /// The first three columns of the inverse ABD matrix; the load has no
    /// moments to go with the others. `None` if there is no inverse.
    inverse: Option<[[f64; 3]; 6]>,
    /// Whether the diagonal of the ABD matrix is still something.
    regular: bool,
}

/// Which plies have failed between the fibres, one bit each.
type FailedPlies = Vec<u64>;

struct FailureBody<'a> {
    plies: Vec<Ply<'a>>,
    kind: LaminateFailureKind,
    /// Longest load that still counts as failure.
    longest: f64,
    /// Every combination of failed plies met so far. Neighbouring directions
    /// go through the same few.
    stiffnesses: HashMap<FailedPlies, Stiffness>,
}

impl<'a> FailureBody<'a> {
    fn new(
        laminate: &Laminate,
        materials: &HashMap<String, Material>,
        criteria: &'a HashMap<String, Box<dyn Criterion>>,
        kind: LaminateFailureKind,
    ) -> Result<Self, LaminateEnvelopeError> {
        let clt = CltLaminate::new(laminate, materials)
            .map_err(LaminateEnvelopeError::Laminate)?;
        if clt.layers().is_empty() {
            return Err(LaminateEnvelopeError::NoLayers);
        }

        let mut plies = Vec::with_capacity(clt.layers().len());
        let mut stiffness = 0.0;
        for (index, layer) in clt.layers().iter().enumerate() {
            let source = &materials[layer.material_id()];
            let primary = layer
                .criterion_id()
                .ok_or_else(|| LaminateEnvelopeError::MissingCriterion(String::new()))?;
            // The ply's whole list, primary first: the minimum over it is the
            // ply's reserve factor, a tie going to the earlier criterion.
            let resolved = layer
                .checks(primary)
                .into_iter()
                .map(|(id, level)| {
                    let level = if kind == LaminateFailureKind::FirstPly { level } else { 1.0 };
                    let criterion = criteria
                        .get(id)
                        .ok_or_else(|| LaminateEnvelopeError::MissingCriterion(id.to_string()))?
                        .as_ref();
                    let parameters = criterion
                        .resolve(source)
                        .map_err(|e| LaminateEnvelopeError::Criterion(e.to_string()))?;
                    match criterion.input_error(source, &parameters) {
                        Some(note) => Err(LaminateEnvelopeError::NoReserveFactor { layer: index, note }),
                        None => Ok((criterion, parameters, level)),
                    }
                })
                .collect::<Result<Vec<_>, _>>()?;

            // The original's degradation: the transverse and shear stiffness
            // simply go, and only the fibre direction is left carrying load.
            let degraded = Material { e_nor: 0.0, nue12: 0.0, g: 0.0, ..source.clone() };
            stiffness += source.e_par * layer.thickness;
            plies.push(Ply {
                intact: PlyState::new(layer.angle_deg, layer.thickness, source.clone()),
                matrix_failed: PlyState::new(layer.angle_deg, layer.thickness, degraded),
                criteria: resolved,
                context: layer.context(),
                transform: mathtools::strain_transform(layer.angle_deg.to_radians()),
                thickness: layer.thickness,
                zm: layer.zm,
            });
        }

        let mut body =
            FailureBody { plies, kind, longest: UNBOUNDED * stiffness, stiffnesses: HashMap::new() };
        let intact = vec![0; body.plies.len().div_ceil(64)];
        if body.stiffness(&intact).inverse.is_none() {
            return Err(LaminateEnvelopeError::Laminate(LaminateError::Singular));
        }
        Ok(body)
    }

    /// Pushes the load along one direction until the laminate fails.
    ///
    /// A note for whoever next finds the numbers suspiciously round: they are.
    /// Once every ply but one has been degraded, the survivor carries the whole
    /// load flow, so its MEAN stress is exactly `n / t` - and with a round
    /// thickness that makes the failure load round too. It is equilibrium, not a
    /// clamp. The surface also stops responding to the fibre modulus for the same
    /// reason: a max-stress fibre failure happens at `eps = R / E`, and the load
    /// is `A eps = (E t)(R / E) = R t`, with E cancelling out.
    fn along(&mut self, direction: [f64; 3]) -> Result<Reach, LaminateEnvelopeError> {
        let ply_count = self.plies.len();
        let mut failed: FailedPlies = vec![0; ply_count.div_ceil(64)];
        let mut failed_count = 0;
        let mut per_ply = vec![Verdict::UNDAMAGED; ply_count];
        let mut best = Reach::none(0.0);

        let mut stiffness = self.stiffness(&failed);
        while let Some(inverse) = stiffness.inverse {
            // Strains from a purely in-plane load.
            let strains: [f64; 6] = std::array::from_fn(|m| {
                let mut sum = 0.0;
                for n in 0..3 {
                    sum += inverse[m][n] * direction[n];
                }
                sum
            });

            let mut governing = f64::MAX;
            let mut governing_layer = None;
            for (index, ply) in self.plies.iter().enumerate() {
                let state = if is_failed(&failed, index) { &ply.matrix_failed } else { &ply.intact };
                let verdict = ply.verdict(state, &strains)?;
                // Otherwise the ply would drop out of the comparison unseen.
                if !(verdict.factor >= 0.0) {
                    return Err(LaminateEnvelopeError::NoReserveFactor {
                        layer: index,
                        note: ReserveFactorNote::Undefined,
                    });
                }
                per_ply[index] = verdict;
                if verdict.factor < governing {
                    governing = verdict.factor;
                    governing_layer = Some(index);
                }
            }

            if governing > best.factor {
                best = Reach {
                    factor: governing,
                    layer: governing_layer,
                    failure_type: governing_layer.map_or(FailureType::Undamaged, |i| per_ply[i].failure_type),
                };
            }

            if self.kind == LaminateFailureKind::FirstPly {
                break;
            }

            // Every ply at (or within EPS of) the governing factor fails in this
            // step - several can go at once, which is why this is a loop and not
            // a single index.
            let mut laminate_failed = false;
            let mut changed = false;
            for (index, verdict) in per_ply.iter().enumerate() {
                if governing * (1.0 + EPS) <= verdict.factor {
                    continue;
                }
                match verdict.failure_type {
                    FailureType::FiberFailure | FailureType::GeneralMaterialFailure => {
                        laminate_failed = true;
                        break;
                    }
                    FailureType::MatrixFailure if !is_failed(&failed, index) => {
                        failed[index / 64] |= 1 << (index % 64);
                        failed_count += 1;
                        changed = true;
                    }
                    _ => {}
                }
            }

            // Without a change the next step would repeat this one for ever.
            if laminate_failed || !changed || failed_count == ply_count {
                break;
            }

            stiffness = self.stiffness(&failed);
            if !stiffness.regular {
                break;
            }
        }

        let length = direction.iter().map(|c| c * c).sum::<f64>().sqrt();
        if best.factor * length > self.longest {
            return Ok(Reach::none(f64::INFINITY));
        }
        Ok(best)
    }

    fn stiffness(&mut self, failed: &FailedPlies) -> Stiffness {
        if let Some(known) = self.stiffnesses.get(failed) {
            return *known;
        }
        let stiffness = self.assemble(failed);
        self.stiffnesses.insert(failed.clone(), stiffness);
        stiffness
    }

    fn assemble(&self, failed: &FailedPlies) -> Stiffness {
        let mut abd = vec![vec![0.0; 6]; 6];
        for (index, ply) in self.plies.iter().enumerate() {
            let state = if is_failed(failed, index) { &ply.matrix_failed } else { &ply.intact };
            let (thickness, zm) = (ply.thickness, ply.zm);
            for m in 0..3 {
                for n in 0..3 {
                    let membrane = state.q_global[m][n] * thickness;
                    abd[m][n] += membrane;
                    abd[m + 3][n] += membrane * zm;
                    abd[m][n + 3] = abd[m + 3][n];
                    abd[m + 3][n + 3] += membrane * (thickness * thickness / 12.0 + zm * zm);
                }
            }
        }
        // The inverse is finite only for a positive definite matrix: the
        // factorisation behind it takes a root of, and divides by, every pivot.
        let inverse = mathtools::get_inverse(&abd);
        let is_inverse = inverse.iter().flatten().all(|v| v.is_finite());
        Stiffness {
            inverse: is_inverse.then(|| std::array::from_fn(|m| std::array::from_fn(|n| inverse[m][n]))),
            regular: (0..6).all(|i| abd[i][i].abs() >= EPS_ZERO),
        }
    }
}

fn is_failed(failed: &FailedPlies, index: usize) -> bool {
    failed[index / 64] & (1 << (index % 64)) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::{default_criterion_registry, MAX_STRESS_ID};
    use crate::model::Layer;

    fn material() -> Material {
        let mut m = Material::new("m", "m", 141000.0, 9340.0, 0.35, 4500.0, 1.7e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 60.0;
        m.set_r_nor_com(200.0);
        m.set_r_shear(90.0);
        m
    }

    fn stack(angles: &[f64]) -> (Laminate, HashMap<String, Material>) {
        let mut materials = HashMap::new();
        materials.insert("m".to_string(), material());
        let mut laminate = Laminate::new("l", "l");
        for (index, angle) in angles.iter().enumerate() {
            let mut layer = Layer::new(format!("l{index}"), "", "m", *angle, 0.125);
            layer.criterion_id = Some(MAX_STRESS_ID.to_string());
            laminate.layers.push(layer);
        }
        (laminate, materials)
    }

    fn run(angles: &[f64], kind: LaminateFailureKind) -> LaminateEnvelope {
        let (laminate, materials) = stack(angles);
        laminate_envelope(
            &laminate,
            &materials,
            &default_criterion_registry(),
            &LaminateEnvelopeInput { kind, alpha_steps: 24, beta_steps: 48 },
        )
        .unwrap()
    }

    #[test]
    fn the_grid_has_the_shape_the_sweep_describes() {
        let envelope = run(&[0.0, 90.0, 90.0, 0.0], LaminateFailureKind::FirstPly);
        assert_eq!(envelope.points.len(), 25);
        assert_eq!(envelope.points[0].len(), 49);
        // Beta closes on itself, so the last column repeats the first.
        for row in &envelope.points {
            for k in 0..3 {
                let (first, last) = (row[0].load.unwrap(), row[48].load.unwrap());
                assert!((first[k] - last[k]).abs() < 1e-6 * envelope.peak.max(1.0));
            }
        }
    }

    /// Every point is a load the laminate fails at, so scaling it back must
    /// bring the reserve factor to one. Checked on the axis crossings, where
    /// the load is a single component and the answer can be reasoned about.
    #[test]
    fn a_point_on_the_surface_is_a_load_that_just_fails() {
        use crate::clt::{determine_values, get_layer_results, Loads};

        let (laminate, materials) = stack(&[0.0, 90.0, 90.0, 0.0]);
        let clt = CltLaminate::new(&laminate, &materials).unwrap();
        let envelope = run(&[0.0, 90.0, 90.0, 0.0], LaminateFailureKind::FirstPly);
        let registry = default_criterion_registry();

        // The tension-side n_x crossing.
        let n_x = envelope.axis_intersections[0].unwrap().max(envelope.axis_intersections[1].unwrap());
        assert!(n_x > 0.0);

        let mut loads = Loads { n_x, ..Default::default() };
        let mut strains = Default::default();
        determine_values(&clt, &mut loads, &mut strains, &[false; 6]);
        let results =
            get_layer_results(&clt, &loads, &strains, &materials, &registry).unwrap();
        let worst = results
            .iter()
            .flat_map(|r| [r.rr_lower.minimal_reserve_factor, r.rr_upper.minimal_reserve_factor])
            .fold(f64::MAX, f64::min);
        assert!(
            (worst - 1.0).abs() < 0.02,
            "a load taken off the surface should have RF = 1, got {worst}"
        );
    }

    /// A cross-ply carries far more along the fibres than across them at 45
    /// degrees - the surface must not come out round.
    #[test]
    fn the_surface_knows_which_way_the_fibres_run() {
        let envelope = run(&[0.0, 0.0, 0.0, 0.0], LaminateFailureKind::FirstPly);
        let n_x = envelope.axis_intersections[0].unwrap().abs().max(envelope.axis_intersections[1].unwrap().abs());
        let n_y = envelope.axis_intersections[2].unwrap().abs().max(envelope.axis_intersections[3].unwrap().abs());
        assert!(n_x > 5.0 * n_y, "unidirectional stack: n_x {n_x} vs n_y {n_y}");
    }

    /// Final failure can only be reached at or beyond first-ply failure: the
    /// path starts there and the reported load is the largest along it.
    #[test]
    fn final_failure_never_reports_less_than_first_ply_failure() {
        let first = run(&[0.0, 45.0, -45.0, 90.0], LaminateFailureKind::FirstPly);
        let last = run(&[0.0, 45.0, -45.0, 90.0], LaminateFailureKind::Final);
        assert_eq!(first.points.len(), last.points.len());

        let mut strictly_larger = 0;
        for (row_first, row_last) in first.points.iter().zip(&last.points) {
            for (a, b) in row_first.iter().zip(row_last) {
                let length = |p: &LaminateEnvelopePoint| p.load.unwrap().iter().map(|v| v * v).sum::<f64>().sqrt();
                let ra = length(a);
                let rb = length(b);
                assert!(rb >= ra * (1.0 - 1e-9), "final {rb} below first-ply {ra}");
                if rb > ra * 1.01 {
                    strictly_larger += 1;
                }
            }
        }
        // And it is not merely the same surface under another name.
        assert!(strictly_larger > 0, "final failure never exceeded first-ply failure");
    }

    #[test]
    fn rejects_degenerate_input() {
        let (laminate, materials) = stack(&[0.0]);
        let registry = default_criterion_registry();
        assert!(matches!(
            laminate_envelope(
                &laminate,
                &materials,
                &registry,
                &LaminateEnvelopeInput { alpha_steps: 1, beta_steps: 4, ..Default::default() }
            ),
            Err(LaminateEnvelopeError::ResolutionTooLow { .. })
        ));
        assert!(matches!(
            laminate_envelope(
                &laminate,
                &materials,
                &registry,
                &LaminateEnvelopeInput { alpha_steps: 4, beta_steps: MAX_STEPS + 1, ..Default::default() }
            ),
            Err(LaminateEnvelopeError::ResolutionTooHigh { .. })
        ));

        let empty = Laminate::new("e", "e");
        assert!(matches!(
            laminate_envelope(&empty, &materials, &registry, &LaminateEnvelopeInput::default()),
            Err(LaminateEnvelopeError::NoLayers)
        ));
    }

    /// The ray through a load meets the surface where the grid does: along a
    /// grid direction, scaled to any length, it reports that grid point.
    #[test]
    fn the_ray_meets_the_surface_where_the_grid_point_is() {
        let angles = [0.0, 45.0, -45.0, 90.0];
        let (laminate, materials) = stack(&angles);
        let registry = default_criterion_registry();
        for kind in [LaminateFailureKind::FirstPly, LaminateFailureKind::Final] {
            let input = LaminateEnvelopeInput { kind, alpha_steps: 12, beta_steps: 24 };
            let envelope = laminate_envelope(&laminate, &materials, &registry, &input).unwrap();
            let d_alpha = std::f64::consts::PI / 12.0;
            let d_beta = 2.0 * std::f64::consts::PI / 24.0;
            for (i, j) in [(6, 0), (6, 6), (3, 5), (9, 17), (2, 11)] {
                let alpha = -std::f64::consts::FRAC_PI_2 + d_alpha * i as f64;
                let beta = d_beta * j as f64;
                let unit = [alpha.sin(), beta.sin() * alpha.cos(), beta.cos() * alpha.cos()];
                let scale = 137.0;
                let load = [unit[0] * scale, unit[1] * scale, unit[2] * scale];
                let ray = laminate_rf_along(&laminate, &materials, &registry, kind, load).unwrap();
                let point = envelope.points[i][j];
                let tolerance = 1e-9 * envelope.peak;
                let failure_load = ray.failure_load.unwrap();
                for ((on_ray, on_grid), applied) in failure_load.iter().zip(point.load.unwrap()).zip(load) {
                    assert!(
                        (on_ray - on_grid).abs() < tolerance,
                        "{kind:?} ({i},{j}): {on_ray} vs {on_grid}"
                    );
                    assert!((ray.rf * applied - on_ray).abs() < tolerance);
                }
                assert_eq!(ray.layer, point.layer);
            }
        }
    }

    /// First-ply failure is linear in the load, so the ray's factor is the
    /// laminate's smallest reserve factor under that load - checked against
    /// the ordinary ply-by-ply analysis, a different code path.
    #[test]
    fn the_first_ply_ray_factor_is_the_smallest_ply_reserve_factor() {
        use crate::clt::{determine_values, get_layer_results, Loads};
        let (laminate, materials) = stack(&[0.0, 45.0, -45.0, 90.0, 90.0, -45.0, 45.0, 0.0]);
        let registry = default_criterion_registry();
        let clt = CltLaminate::new(&laminate, &materials).unwrap();
        for load in [[120.0, -30.0, 15.0], [-80.0, 60.0, 0.0], [0.0, 0.0, 45.0]] {
            let ray = laminate_rf_along(&laminate, &materials, &registry, LaminateFailureKind::FirstPly, load)
                .unwrap();
            let mut loads = Loads { n_x: load[0], n_y: load[1], n_xy: load[2], ..Default::default() };
            let mut strains = Default::default();
            determine_values(&clt, &mut loads, &mut strains, &[false; 6]);
            let results = get_layer_results(&clt, &loads, &strains, &materials, &registry).unwrap();
            let (worst, worst_type) = results
                .iter()
                .flat_map(|r| [&r.rr_lower, &r.rr_upper])
                .fold((f64::MAX, FailureType::Undamaged), |acc, rf| {
                    if rf.minimal_reserve_factor < acc.0 { (rf.minimal_reserve_factor, rf.failure_type) } else { acc }
                });
            assert!((ray.rf - worst).abs() < 1e-9 * worst, "{load:?}: {} vs {worst}", ray.rf);
            assert_eq!(ray.failure_type, worst_type);
        }
        assert_eq!(
            laminate_rf_along(&laminate, &materials, &registry, LaminateFailureKind::FirstPly, [0.0; 3]),
            Err(LaminateEnvelopeError::ZeroLoad)
        );
    }

    /// The case that used to hang: a criterion that sees nothing in the
    /// direction it is asked about. Fibre failure on a single 0 degree ply
    /// under pure shear flow never fails, so no step broke a ply and every step
    /// repeated the one before. The surface is open there.
    #[test]
    fn a_direction_without_failure_leaves_the_surface_open() {
        let (mut laminate, materials) = stack(&[0.0]);
        laminate.layers[0].criterion_id = Some(crate::failure::FIBRE_FAILURE_ID.to_string());
        let envelope = laminate_envelope(
            &laminate,
            &materials,
            &default_criterion_registry(),
            &LaminateEnvelopeInput { kind: LaminateFailureKind::Final, alpha_steps: 2, beta_steps: 4 },
        )
        .unwrap();
        // Two steps are four, so that the axes are on the grid.
        assert_eq!(envelope.points.len(), 5);
        assert_eq!(envelope.axis_intersections[2..], [None; 4]);
        assert!((envelope.axis_intersections[0].unwrap() - 250.0).abs() < 1e-9);
        assert!((envelope.axis_intersections[1].unwrap() + 150.0).abs() < 1e-9);
        // The axis crossings are not at the largest load: a bit of transverse
        // stress lengthens the fibre's way to failure.
        assert!(envelope.peak.is_finite() && envelope.peak >= 250.0);
    }

    /// Several workers get the same surface as one.
    #[test]
    fn the_rows_add_up_to_the_whole() {
        let (laminate, materials) = stack(&[0.0, 45.0, -45.0, 90.0, 30.0]);
        let registry = default_criterion_registry();
        let input =
            LaminateEnvelopeInput { kind: LaminateFailureKind::Final, alpha_steps: 9, beta_steps: 13 };
        let whole = laminate_envelope(&laminate, &materials, &registry, &input).unwrap();
        let count = laminate_envelope_row_count(&input).unwrap();
        assert_eq!((count, whole.points[0].len()), (13, 17));

        let mut parts = Vec::new();
        for rows in [0..5, 5..6, 6..count] {
            parts.extend(laminate_envelope_rows(&laminate, &materials, &registry, &input, rows).unwrap());
        }
        let assembled = assemble_laminate_envelope(parts, &input).unwrap();
        assert_eq!(assembled.points, whole.points);
        assert_eq!(assembled.peak, whole.peak);
        assert_eq!(assembled.axis_intersections, whole.axis_intersections);

        assert!(laminate_envelope_rows(&laminate, &materials, &registry, &input, 0..count + 1).is_err());
        assert!(assemble_laminate_envelope(whole.points[1..].to_vec(), &input).is_err());
    }

    /// A ply without a strength used to count as one that never fails.
    #[test]
    fn a_missing_strength_is_an_error() {
        let (laminate, mut materials) = stack(&[0.0, 90.0]);
        materials.get_mut("m").unwrap().r_shear = 0.0;
        let result = laminate_envelope(
            &laminate,
            &materials,
            &default_criterion_registry(),
            &LaminateEnvelopeInput::default(),
        );
        assert!(matches!(result, Err(LaminateEnvelopeError::NoReserveFactor { layer: 0, .. })));
    }

    /// The reference plane moves the plies, not the load a symmetric stack
    /// carries - but with an offset the same in-plane load also bends it.
    #[test]
    fn the_offset_of_the_laminate_is_kept() {
        let (mut laminate, materials) = stack(&[0.0, 90.0, 90.0, 0.0]);
        let registry = default_criterion_registry();
        let ray = |laminate: &Laminate| {
            laminate_rf_along(laminate, &materials, &registry, LaminateFailureKind::FirstPly, [1.0, 0.0, 0.0])
                .unwrap()
                .rf
        };
        let centred = ray(&laminate);
        laminate.offset = 0.25;
        assert!(ray(&laminate) < 0.9 * centred);
    }
}
