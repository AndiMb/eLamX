//! Static CLT solver operations.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory/src/de/elamx/clt/{CLT_Calculator,CLT_LayerResult}.java
//!
//! `determineValuesLastPlyFailure` from the Java original lives in its own
//! module, `clt::last_ply_failure`, since it is a loop around the two
//! functions here rather than another operation beside them.

use super::laminate::CltLaminate;
use super::loads::Loads;
use super::strains::Strains;
use crate::failure::{
    governing_index, Criterion, CriterionError, CriterionRegistry, ReserveFactor,
};
use crate::mathtools;
use crate::model::{Material, StressStrainState};
use std::collections::HashMap;

/// Hygrothermal (temperature- and moisture-induced) forces and moments acting
/// on the laminate, in the order N_x, N_y, N_xy, M_x, M_y, M_xy.
pub fn hygro_thermal_forces(lam: &CltLaminate, loads: &Loads) -> [f64; 6] {
    if loads.delta_h == 0.0 && loads.delta_t == 0.0 {
        return [0.0; 6];
    }

    let mut nt = vec![0.0, 0.0, 0.0];
    let mut mt = vec![0.0, 0.0, 0.0];
    for layer in lam.layers() {
        let angle_rad = layer.angle_deg.to_radians();
        let q_matrix = layer.q_matrix_global();

        let alpha_i = calc_angle_i(layer.alpha_t_par(), layer.alpha_t_nor(), angle_rad);
        let beta_i = calc_angle_i(layer.beta_par(), layer.beta_nor(), angle_rad);
        let hygro_coeff = calc_hygro_coeff(&alpha_i, &beta_i, loads.delta_t, loads.delta_h);

        let qalpha = mathtools::mat_vec_mult(&q_matrix, &hygro_coeff);
        let qalpha_t = mathtools::multiply(&qalpha, layer.thickness);
        nt = mathtools::add(&nt, &qalpha_t);

        let qalpha_tz = mathtools::multiply(&qalpha_t, layer.zm);
        mt = mathtools::add(&mt, &qalpha_tz);
    }

    [nt[0], nt[1], nt[2], mt[0], mt[1], mt[2]]
}

fn calc_angle_i(par: f64, nor: f64, angle_rad: f64) -> Vec<f64> {
    let c = angle_rad.cos();
    let c2 = c * c;
    let s = angle_rad.sin();
    let s2 = s * s;
    vec![
        par * c2 + nor * s2,
        par * s2 + nor * c2,
        2.0 * (par - nor) * s * c,
    ]
}

fn calc_hygro_coeff(alpha_i: &[f64], beta_i: &[f64], delta_t: f64, delta_h: f64) -> Vec<f64> {
    alpha_i
        .iter()
        .zip(beta_i)
        .map(|(a, b)| a * delta_t + b * delta_h)
        .collect()
}

/// Solves for the not-yet-known loads or strains via the ABD system, given a
/// per-degree-of-freedom flag for whether the strain (`true`) or the load
/// (`false`) is prescribed. Mutates `loads` and `strains` with the results,
/// mirroring `CLT_Calculator.determineValues`.
pub fn determine_values(
    lam: &CltLaminate,
    loads: &mut Loads,
    strains: &mut Strains,
    use_strain: &[bool; 6],
) {
    let formom = loads.force_moment_vector();
    let epskappa = strains.epsilon_kappa_vector();
    let t_force = hygro_thermal_forces(lam, loads);

    let mut rhs = [0.0; 6];
    for i in 0..6 {
        rhs[i] = if use_strain[i] {
            epskappa[i]
        } else {
            formom[i] + t_force[i]
        };
    }

    let mut results = mathtools::solve_ab_with_exchange(lam.abd_matrix(), &rhs, use_strain);

    for i in 0..6 {
        if use_strain[i] {
            results[i] -= t_force[i];
        }
    }

    if use_strain[0] {
        loads.n_x = results[0];
    } else {
        strains.epsilon_x = results[0];
    }
    if use_strain[1] {
        loads.n_y = results[1];
    } else {
        strains.epsilon_y = results[1];
    }
    if use_strain[2] {
        loads.n_xy = results[2];
    } else {
        strains.gamma_xy = results[2];
    }
    if use_strain[3] {
        loads.m_x = results[3];
    } else {
        strains.kappa_x = results[3];
    }
    if use_strain[4] {
        loads.m_y = results[4];
    } else {
        strains.kappa_y = results[4];
    }
    if use_strain[5] {
        loads.m_xy = results[5];
    } else {
        strains.kappa_xy = results[5];
    }

    loads.set_hygrothermal_forces_vector(t_force);
}

/// Mid-plane strains and curvatures, split into the part from temperature and
/// moisture and the part from the prescribed loads and strains.
///
/// It is what a reserve factor needs that is to refer to the mechanical load
/// alone, while `delta_t` and `delta_h` stay as they are.
#[derive(Debug, Clone, Copy)]
pub struct StrainParts {
    constant: [f64; 6],
    variable: [f64; 6],
    delta_t: f64,
    delta_h: f64,
}

impl StrainParts {
    /// The split for loads and strains as [`determine_values`] took them or
    /// left them. `None` without temperature and moisture change: there is no
    /// constant part then, and the ordinary reserve factor is the answer.
    pub fn of(lam: &CltLaminate, loads: &Loads, strains: &Strains, use_strain: &[bool; 6]) -> Option<Self> {
        if loads.delta_t == 0.0 && loads.delta_h == 0.0 {
            return None;
        }
        let solve = |mut loads: Loads, mut strains: Strains| {
            determine_values(lam, &mut loads, &mut strains, use_strain);
            strains.epsilon_kappa_vector()
        };
        let hygrothermal =
            Loads { delta_t: loads.delta_t, delta_h: loads.delta_h, ..Default::default() };
        let mechanical = Loads { delta_t: 0.0, delta_h: 0.0, ..*loads };
        Some(StrainParts {
            constant: solve(hygrothermal, Strains::default()),
            variable: solve(mechanical, *strains),
            delta_t: loads.delta_t,
            delta_h: loads.delta_h,
        })
    }

    /// The constant and the variable part of strains and curvatures.
    pub fn mid_plane(&self) -> ([f64; 6], [f64; 6]) {
        (self.constant, self.variable)
    }

    fn states(&self, layer: &super::CltLayer, position: super::LayerPosition) -> [StressStrainState; 2] {
        [
            layer.stress_state(&self.constant, self.delta_t, self.delta_h, position, false).0,
            layer.stress_state(&self.variable, 0.0, 0.0, position, false).0,
        ]
    }

    /// Smallest factor on the variable load at which a fibre strain reaches
    /// the magnitude `limit`; 0 if the constant part reaches it by itself.
    pub fn strain_reserve_factor(&self, lam: &CltLaminate, limit: f64) -> f64 {
        let mut min = f64::INFINITY;
        for layer in lam.layers() {
            for position in [super::LayerPosition::Lower, super::LayerPosition::Upper] {
                let [constant, variable] = self.states(layer, position);
                let (c, v) = (constant.strain[0], variable.strain[0]);
                if c.abs() >= limit {
                    return 0.0;
                }
                if v != 0.0 {
                    min = min.min((limit - v.signum() * c) / v.abs());
                }
            }
        }
        min
    }
}

/// Laminate thermal expansion coefficients (alpha_x, alpha_y, alpha_xy),
/// derived from a unit temperature change.
pub fn alpha_global(lam: &CltLaminate) -> [f64; 3] {
    let loads = Loads {
        delta_t: 1.0,
        ..Default::default()
    };
    let therm_force = hygro_thermal_forces(lam, &loads);
    let mut alpha_t = [0.0; 3];
    for (ii, slot) in alpha_t.iter_mut().enumerate() {
        let mut acc = 0.0;
        for jj in 0..6 {
            acc += lam.abd_inv_matrix()[ii][jj] * therm_force[jj];
        }
        *slot = acc;
    }
    alpha_t
}

/// Laminate moisture expansion coefficients (beta_x, beta_y, beta_xy), derived
/// from a unit relative-humidity change.
pub fn beta_global(lam: &CltLaminate) -> [f64; 3] {
    let loads = Loads {
        delta_h: 1.0,
        ..Default::default()
    };
    let hygral_force = hygro_thermal_forces(lam, &loads);
    let mut beta = [0.0; 3];
    for (ii, slot) in beta.iter_mut().enumerate() {
        let mut acc = 0.0;
        for jj in 0..6 {
            acc += lam.abd_inv_matrix()[ii][jj] * hygral_force[jj];
        }
        *slot = acc;
    }
    beta
}

/// Per-layer stress/strain state and reserve factor at both the upper and
/// lower surface of a ply. Reference: CLT_LayerResult.java.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LayerResult {
    /// Stacking-order position (1-based), matching `CltLayer::number`.
    pub layer_number: usize,
    pub sss_lower: StressStrainState,
    pub sss_upper: StressStrainState,
    pub sss_lower_global: StressStrainState,
    pub sss_upper_global: StressStrainState,
    /// The governing reserve factor at the lower surface: the smallest over
    /// the ply's criteria, its `failure_name`/`failure_type` those of the
    /// criterion that produced it.
    pub rr_lower: ReserveFactor,
    pub rr_upper: ReserveFactor,
    /// `true` if either surface's reserve factor is below 1.0. A surface whose
    /// factor could not be determined (see `ReserveFactor::note`) does not count
    /// as failed - nor as safe.
    pub failed: bool,
    /// Id of the criterion that governs `rr_lower` - the ply's primary
    /// criterion (Puck when none is assigned) unless an extra criterion is
    /// strictly smaller.
    pub governing_lower: String,
    pub governing_upper: String,
    /// Every criterion's own reserve factors, primary first. Filled only when
    /// the ply has extra criteria; with one criterion it would just repeat
    /// `rr_lower`/`rr_upper`.
    pub by_criterion: Vec<CriterionRf>,
    /// Load level of `governing_lower`; the reserve factors already contain it.
    #[serde(skip_serializing_if = "is_full_load")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<f64>"))]
    pub level_lower: f64,
    #[serde(skip_serializing_if = "is_full_load")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<f64>"))]
    pub level_upper: f64,
    /// The middle of the ply, if asked for. It can be the worst place of the
    /// ply: a criterion whose failure surface is not convex, LaRC03 or Hashin
    /// for instance, may have a smaller reserve factor there than at both
    /// surfaces.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub middle: Option<MidPly>,
}

fn is_full_load(level: &f64) -> bool {
    *level == 1.0
}

/// What a [`LayerResult`] has of the surfaces, in the middle of the ply.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct MidPly {
    pub sss: StressStrainState,
    pub sss_global: StressStrainState,
    pub rr: ReserveFactor,
    pub governing: String,
    #[serde(skip_serializing_if = "is_full_load")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<f64>"))]
    pub level: f64,
}

/// One criterion's reserve factors at both surfaces of a ply.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CriterionRf {
    pub id: String,
    pub rr_lower: ReserveFactor,
    pub rr_upper: ReserveFactor,
    /// Load level of the criterion; the reserve factors already contain it.
    #[serde(skip_serializing_if = "is_full_load")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<f64>"))]
    pub level: f64,
}

/// A layer could not be evaluated: its material or failure criterion isn't in
/// the catalog/registry passed in, or the criterion itself reported an error
/// (see [`CriterionError`]).
#[derive(Debug, Clone, PartialEq)]
pub enum LayerResultError {
    MissingMaterial(String),
    MissingCriterion(String),
    Criterion(CriterionError),
}

impl std::fmt::Display for LayerResultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LayerResultError::MissingMaterial(id) => write!(f, "material '{id}' not found"),
            LayerResultError::MissingCriterion(id) => {
                write!(f, "failure criterion '{id}' not found in the registry")
            }
            LayerResultError::Criterion(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LayerResultError {}

impl From<CriterionError> for LayerResultError {
    fn from(e: CriterionError) -> Self {
        LayerResultError::Criterion(e)
    }
}

/// Evaluates every layer's stress/strain state and reserve factor for the
/// given loads/strains. `materials` and `criteria` must contain every
/// material/criterion referenced by the laminate's layers.
pub fn get_layer_results(
    lam: &CltLaminate,
    load: &Loads,
    strain: &Strains,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<Vec<LayerResult>, LayerResultError> {
    layer_results_of_parts(lam, load, strain, None, materials, criteria)
}

/// Both functions around this one, with the middle of the plies as well: their
/// reserve factors refer to the prescribed loads only with
/// `keep_hygrothermal`.
#[allow(clippy::too_many_arguments)]
pub fn get_layer_results_with_middle(
    lam: &CltLaminate,
    load: &Loads,
    strain: &Strains,
    use_strain: &[bool; 6],
    keep_hygrothermal: bool,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<Vec<LayerResult>, LayerResultError> {
    let parts = if keep_hygrothermal { StrainParts::of(lam, load, strain, use_strain) } else { None };
    let epskappa = strain.epsilon_kappa_vector();
    layer_results_with(lam, materials, criteria, parts.as_ref(), true, |cl, position| {
        cl.stress_state(&epskappa, load.delta_t, load.delta_h, position, true)
    })
}

/// Like [`get_layer_results`], but the reserve factors refer to the prescribed
/// loads and strains only, while `delta_t` and `delta_h` stay constant.
/// `use_strain` as in [`determine_values`]. Reference: the
/// `keepHygrothermalConstant` variant of `CLT_Calculator.getLayerResults`.
///
/// A ply that fails under temperature and moisture alone has a reserve factor
/// of 0. Without either, the result is that of [`get_layer_results`].
pub fn get_layer_results_keeping_hygrothermal(
    lam: &CltLaminate,
    load: &Loads,
    strain: &Strains,
    use_strain: &[bool; 6],
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<Vec<LayerResult>, LayerResultError> {
    let parts = StrainParts::of(lam, load, strain, use_strain);
    layer_results_of_parts(lam, load, strain, parts.as_ref(), materials, criteria)
}

/// The two functions above in one, for a caller that needs the split itself.
pub(super) fn layer_results_of_parts(
    lam: &CltLaminate,
    load: &Loads,
    strain: &Strains,
    parts: Option<&StrainParts>,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<Vec<LayerResult>, LayerResultError> {
    let epskappa = strain.epsilon_kappa_vector();
    layer_results_with(lam, materials, criteria, parts, false, |cl, position| {
        cl.stress_state(&epskappa, load.delta_t, load.delta_h, position, true)
    })
}

/// Axisymmetric (pressure vessel) variant of [`get_layer_results`], where the
/// hoop strain is derived from the mean radius rather than a linear
/// through-thickness strain. Reference: `CLT_Calculator.getLayerResults_radial`.
pub fn get_layer_results_radial(
    lam: &CltLaminate,
    load: &Loads,
    strain: &Strains,
    mean_radius: f64,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<Vec<LayerResult>, LayerResultError> {
    let epskappa = strain.epsilon_kappa_vector();
    layer_results_with(lam, materials, criteria, None, false, |cl, position| {
        cl.stress_state_radial(&epskappa, load.delta_t, load.delta_h, position, mean_radius, true)
    })
}

fn layer_results_with(
    lam: &CltLaminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    parts: Option<&StrainParts>,
    with_middle: bool,
    state_at: impl Fn(
        &super::CltLayer,
        super::LayerPosition,
    ) -> (StressStrainState, Option<StressStrainState>),
) -> Result<Vec<LayerResult>, LayerResultError> {
    use super::LayerPosition::{Lower, Middle, Upper};

    lam.layers()
        .iter()
        .map(|cl| {
            let material = materials
                .get(cl.material_id())
                .ok_or_else(|| LayerResultError::MissingMaterial(cl.material_id().to_string()))?;
            let primary = cl.criterion_id().unwrap_or(crate::failure::PUCK_ID);
            let resolved = cl
                .checks(primary)
                .into_iter()
                .map(|(id, level)| {
                    criteria
                        .get(id)
                        .map(|c| Check { id, level, criterion: c.as_ref() })
                        .ok_or_else(|| LayerResultError::MissingCriterion(id.to_string()))
                })
                .collect::<Result<Vec<Check>, _>>()?;

            let context = cl.context();
            let (sss_lower, sss_lower_global) = state_at(cl, Lower);
            let (sss_upper, sss_upper_global) = state_at(cl, Upper);

            let evaluate = |state: &StressStrainState, position| {
                let split = parts.map(|p| p.states(cl, position));
                resolved
                    .iter()
                    .map(|c| {
                        let full = match &split {
                            Some([constant, variable]) => {
                                c.criterion.load_factor(material, Some(&context), constant, variable)
                            }
                            None => c.criterion.reserve_factor(material, Some(&context), state),
                        };
                        Ok(full?.at_level(c.level))
                    })
                    .collect::<Result<Vec<ReserveFactor>, CriterionError>>()
            };
            let lower_rfs = evaluate(&sss_lower, Lower)?;
            let upper_rfs = evaluate(&sss_upper, Upper)?;
            let middle = with_middle
                .then(|| {
                    let (sss, sss_global) = state_at(cl, Middle);
                    let rfs = evaluate(&sss, Middle)?;
                    let index = governing(&rfs);
                    Ok::<_, CriterionError>(MidPly {
                        sss,
                        sss_global: sss_global.expect("calc_global was requested"),
                        governing: resolved[index].id.to_string(),
                        level: resolved[index].level,
                        rr: rfs.into_iter().nth(index).expect("index from the same list"),
                    })
                })
                .transpose()?;
            let governing = GoverningPair::new(&resolved, lower_rfs, upper_rfs);

            let failed = governing.rr_lower.minimal_reserve_factor < 1.0
                || governing.rr_upper.minimal_reserve_factor < 1.0
                || middle.as_ref().is_some_and(|m| m.rr.minimal_reserve_factor < 1.0);

            Ok(LayerResult {
                layer_number: cl.number,
                sss_lower,
                sss_upper,
                sss_lower_global: sss_lower_global.expect("calc_global was requested"),
                sss_upper_global: sss_upper_global.expect("calc_global was requested"),
                rr_lower: governing.rr_lower,
                rr_upper: governing.rr_upper,
                failed,
                governing_lower: governing.governing_lower,
                governing_upper: governing.governing_upper,
                by_criterion: governing.by_criterion,
                level_lower: governing.level_lower,
                level_upper: governing.level_upper,
                middle,
            })
        })
        .collect()
}

/// A criterion of a ply with the load level at which it has to hold.
struct Check<'a> {
    id: &'a str,
    level: f64,
    criterion: &'a dyn Criterion,
}

fn governing(factors: &[ReserveFactor]) -> usize {
    governing_index(factors.iter().map(|rf| rf.minimal_reserve_factor)).expect("a ply always has at least one criterion")
}

/// The minimum over a ply's criteria at both surfaces, picked independently
/// per surface (the lower surface may be governed by one criterion, the upper
/// by another).
struct GoverningPair {
    rr_lower: ReserveFactor,
    rr_upper: ReserveFactor,
    governing_lower: String,
    governing_upper: String,
    level_lower: f64,
    level_upper: f64,
    by_criterion: Vec<CriterionRf>,
}

impl GoverningPair {
    fn new(
        resolved: &[Check],
        lower: Vec<ReserveFactor>,
        upper: Vec<ReserveFactor>,
    ) -> Self {
        let lower_index = governing(&lower);
        let upper_index = governing(&upper);
        let by_criterion = if resolved.len() > 1 {
            resolved
                .iter()
                .zip(lower.iter().zip(&upper))
                .map(|(check, (l, u))| CriterionRf {
                    id: check.id.to_string(),
                    level: check.level,
                    rr_lower: l.clone(),
                    rr_upper: u.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };
        GoverningPair {
            rr_lower: lower.into_iter().nth(lower_index).expect("index from the same list"),
            rr_upper: upper.into_iter().nth(upper_index).expect("index from the same list"),
            governing_lower: resolved[lower_index].id.to_string(),
            governing_upper: resolved[upper_index].id.to_string(),
            level_lower: resolved[lower_index].level,
            level_upper: resolved[upper_index].level,
            by_criterion,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathtools::mat_vec_mult;
    use crate::model::{Laminate, Layer, Material};
    use std::collections::HashMap;

    fn materials_map() -> HashMap<String, Material> {
        let mut m = HashMap::new();
        m.insert(
            "mat".to_string(),
            Material::new("mat", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9),
        );
        m
    }

    fn sample_laminate() -> CltLaminate {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "45", "mat", 45.0, 0.15));
        lam.layers.push(Layer::new("l2", "-45", "mat", -45.0, 0.15));
        lam.layers.push(Layer::new("l3", "90", "mat", 90.0, 0.2));
        CltLaminate::new(&lam, &materials_map()).unwrap()
    }

    fn material_with_strengths() -> Material {
        let mut m = Material::new("mat", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 50.0;
        m.set_r_nor_com(150.0);
        m.set_r_shear(70.0);
        m
    }

    fn single_layer_laminate(
        criterion_id: Option<&str>,
    ) -> (CltLaminate, HashMap<String, Material>) {
        let mut lam = Laminate::new("id", "lam");
        let mut layer = Layer::new("l0", "0", "mat", 0.0, 0.2);
        layer.criterion_id = criterion_id.map(str::to_string);
        lam.layers.push(layer);

        let mut materials = HashMap::new();
        materials.insert("mat".to_string(), material_with_strengths());

        let clt = CltLaminate::new(&lam, &materials).unwrap();
        (clt, materials)
    }

    #[test]
    fn hygro_thermal_forces_are_zero_without_temperature_or_moisture_change() {
        let clt = sample_laminate();
        let loads = Loads::default();
        assert_eq!(hygro_thermal_forces(&clt, &loads), [0.0; 6]);
    }

    #[test]
    fn determine_values_with_all_strains_prescribed_matches_abd_times_strain() {
        let clt = sample_laminate();
        let mut loads = Loads::default();
        let mut strains = Strains {
            epsilon_x: 0.001,
            epsilon_y: -0.0004,
            gamma_xy: 0.0002,
            kappa_x: 0.01,
            kappa_y: -0.005,
            kappa_xy: 0.002,
        };
        let use_strain = [true; 6];

        determine_values(&clt, &mut loads, &mut strains, &use_strain);

        let expected = mat_vec_mult(clt.abd_matrix(), strains.epsilon_kappa_vector().as_ref());
        let actual = loads.force_moment_vector();
        for i in 0..6 {
            assert!(
                (actual[i] - expected[i]).abs() < 1e-6,
                "index {i}: {} vs {}",
                actual[i],
                expected[i]
            );
        }
    }

    #[test]
    fn determine_values_recovers_prescribed_strain_via_mixed_boundary_conditions() {
        let clt = sample_laminate();

        // Ground truth: prescribe all strains, read off the resulting loads.
        let mut loads_all_strain = Loads::default();
        let mut strains_all_strain = Strains {
            epsilon_x: 0.001,
            epsilon_y: -0.0004,
            gamma_xy: 0.0002,
            kappa_x: 0.01,
            kappa_y: -0.005,
            kappa_xy: 0.002,
        };
        determine_values(
            &clt,
            &mut loads_all_strain,
            &mut strains_all_strain,
            &[true; 6],
        );

        // Now prescribe N_x (from the ground truth) instead of epsilon_x, and
        // check that epsilon_x is recovered as the corresponding unknown.
        let mut use_strain = [true; 6];
        use_strain[0] = false;
        let mut loads = Loads {
            n_x: loads_all_strain.n_x,
            ..Default::default()
        };
        let mut strains = strains_all_strain;
        strains.epsilon_x = 0.0; // now unknown

        determine_values(&clt, &mut loads, &mut strains, &use_strain);

        assert!((strains.epsilon_x - strains_all_strain.epsilon_x).abs() < 1e-9);
        assert!((loads.n_y - loads_all_strain.n_y).abs() < 1e-6);
    }

    #[test]
    fn alpha_and_beta_global_are_zero_for_a_quasi_isotropic_balanced_layup() {
        let clt = sample_laminate();
        let alpha = alpha_global(&clt);
        let beta = beta_global(&clt);
        // [0/45/-45/90] is balanced: no shear-extension coupling for thermal/moisture loads.
        assert!(alpha[2].abs() < 1e-12);
        assert!(beta[2].abs() < 1e-12);
    }

    #[test]
    fn get_layer_results_reports_not_failed_under_a_small_load() {
        let (clt, materials) = single_layer_laminate(Some(crate::failure::MAX_STRESS_ID));
        let registry = crate::failure::default_criterion_registry();
        let mut loads = Loads {
            n_x: 10.0,
            ..Default::default()
        };
        let mut strains = Strains::default();
        determine_values(&clt, &mut loads, &mut strains, &[false; 6]);

        let results = get_layer_results(&clt, &loads, &strains, &materials, &registry).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].layer_number, 1);
        assert!(!results[0].failed);
        assert!(results[0].rr_lower.minimal_reserve_factor > 1.0);
    }

    #[test]
    fn get_layer_results_reports_failed_when_reserve_factor_drops_below_one() {
        let (clt, materials) = single_layer_laminate(Some(crate::failure::MAX_STRESS_ID));
        let registry = crate::failure::default_criterion_registry();
        // Large enough N_x to push the fiber-direction stress past R_par_ten = 2000.
        let mut loads = Loads {
            n_x: 1000.0,
            ..Default::default()
        };
        let mut strains = Strains::default();
        determine_values(&clt, &mut loads, &mut strains, &[false; 6]);

        let results = get_layer_results(&clt, &loads, &strains, &materials, &registry).unwrap();
        assert!(results[0].failed);
    }

    #[test]
    fn get_layer_results_defaults_to_puck_when_layer_has_no_criterion_assigned() {
        let (clt, mut materials) = single_layer_laminate(None);
        materials.get_mut("mat").unwrap().additional_values = HashMap::from([
            (crate::failure::PSPD.to_string(), 0.3),
            (crate::failure::PSPZ.to_string(), 0.35),
            (crate::failure::A0.to_string(), 0.5),
            (crate::failure::LAMBDA_MIN.to_string(), 0.5),
        ]);
        let registry = crate::failure::default_criterion_registry();
        let mut loads = Loads {
            n_x: 10.0,
            ..Default::default()
        };
        let mut strains = Strains::default();
        determine_values(&clt, &mut loads, &mut strains, &[false; 6]);

        let results = get_layer_results(&clt, &loads, &strains, &materials, &registry).unwrap();
        assert!(!results[0].failed);
    }

    #[test]
    fn get_layer_results_reports_missing_criterion_as_an_error() {
        let (clt, materials) = single_layer_laminate(Some("not-a-real-criterion"));
        let registry = crate::failure::default_criterion_registry();
        let loads = Loads::default();
        let strains = Strains::default();

        let result = get_layer_results(&clt, &loads, &strains, &materials, &registry);
        assert_eq!(
            result.unwrap_err(),
            LayerResultError::MissingCriterion("not-a-real-criterion".to_string())
        );
    }
}
