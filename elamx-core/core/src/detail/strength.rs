//! Strength of a laminate in its plane with the middle of the plies, the
//! governing place, and all load cases of a laminate side by side.
//!
//! The reserve factors are those of [`crate::clt`]; a ply may have several
//! criteria, each with its load level (`Layer::criterion_level`).
//! Reference: `StrengthCheck.java`, `LoadCaseOverview.java`.

use super::interlaminar::{self, InterlaminarResult, TransverseForces};
use super::{core, DetailError, DetailNote};
use crate::clt::{determine_values, get_layer_results_with_middle, CltLaminate, LayerResult, Loads, Strains};
use crate::failure::{is_more_critical, CriterionRegistry, ReserveFactor};
use crate::model::Material;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// What a load case prescribes; as `NamedCalculation` of a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LoadCase {
    #[serde(default)]
    pub name: String,
    pub loads: Loads,
    #[serde(default)]
    pub strains: Strains,
    /// `true` prescribes the strain, `false` the load.
    #[serde(default)]
    pub use_strain: [bool; 6],
    /// Whether the reserve factors refer to the mechanical loads only.
    #[serde(default)]
    pub keep_hygrothermal_constant: bool,
    #[serde(default)]
    pub transverse: TransverseForces,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum PlyPosition {
    Top,
    Middle,
    Bottom,
}

impl PlyPosition {
    pub const ALL: [PlyPosition; 3] = [PlyPosition::Top, PlyPosition::Middle, PlyPosition::Bottom];

    /// Reserve factor, criterion and load level at this place.
    pub(super) fn of(self, result: &LayerResult) -> Option<(&ReserveFactor, &str, f64)> {
        match self {
            PlyPosition::Top => Some((&result.rr_upper, &result.governing_upper, result.level_upper)),
            PlyPosition::Middle => result.middle.as_ref().map(|m| (&m.rr, m.governing.as_str(), m.level)),
            PlyPosition::Bottom => Some((&result.rr_lower, &result.governing_lower, result.level_lower)),
        }
    }
}

/// The place with the smallest reserve factor. One that could not be
/// determined counts as the smallest, see `ReserveFactor::note`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CriticalPly {
    pub layer_number: usize,
    pub position: PlyPosition,
    /// Id of the criterion and its load level, which `reserve_factor` contains.
    pub criterion: String,
    pub level: f64,
    pub reserve_factor: ReserveFactor,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct StrengthResult {
    /// The load case with what was not prescribed.
    pub loads: Loads,
    pub strains: Strains,
    /// Each with its middle.
    pub layers: Vec<LayerResult>,
    pub critical: CriticalPly,
    pub notes: Vec<DetailNote>,
}

pub fn calculate(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    case: &LoadCase,
) -> Result<StrengthResult, DetailError> {
    super::check_laminate(laminate)?;
    let keep = case.keep_hygrothermal_constant;
    let (mut loads, mut strains) = (case.loads, case.strains);
    determine_values(laminate, &mut loads, &mut strains, &case.use_strain);
    if !loads.force_moment_vector().iter().chain(&strains.epsilon_kappa_vector()).all(|v| v.is_finite()) {
        return Err(DetailError::Loads);
    }
    let layers = get_layer_results_with_middle(laminate, &loads, &strains, &case.use_strain, keep, materials, criteria)
        .map_err(core)?;
    let critical = critical(&layers).expect("there is at least one ply");
    let residual = keep && critical.reserve_factor.minimal_reserve_factor == 0.0;
    let notes = if residual { vec![DetailNote::ResidualStresses] } else { Vec::new() };
    Ok(StrengthResult { loads, strains, layers, critical, notes })
}

fn critical(layers: &[LayerResult]) -> Option<CriticalPly> {
    let mut critical: Option<CriticalPly> = None;
    for layer in layers {
        for position in PlyPosition::ALL {
            let Some((factor, criterion, level)) = position.of(layer) else { continue };
            let smallest = critical.as_ref().map(|c| c.reserve_factor.minimal_reserve_factor);
            if smallest.is_none_or(|smallest| is_more_critical(factor.minimal_reserve_factor, smallest)) {
                critical = Some(CriticalPly {
                    layer_number: layer.layer_number,
                    position,
                    criterion: criterion.to_string(),
                    level,
                    reserve_factor: factor.clone(),
                });
            }
        }
    }
    critical
}

/// The smallest reserve factor of a load case: at every calculated place of
/// every ply, with all criteria and load levels, and with `shear` between the
/// plies. NaN if one of them is not known.
pub fn smallest_reserve_factor(layers: &[LayerResult], shear: Option<&InterlaminarResult>) -> f64 {
    let places = layers.iter().flat_map(|layer| PlyPosition::ALL.into_iter().filter_map(move |position| position.of(layer)));
    let between = shear.into_iter().flat_map(|result| &result.plies).map(|ply| match ply.reserve_factor {
        Some(factor) => factor,
        None if ply.strength_missing => f64::NAN,
        None => f64::INFINITY,
    });
    let mut smallest = f64::INFINITY;
    for factor in places.map(|(factor, _, _)| factor.minimal_reserve_factor).chain(between) {
        if is_more_critical(factor, smallest) {
            smallest = factor;
        }
    }
    smallest
}

/// The governing ply for interlaminar shear.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CriticalShear {
    pub layer_number: usize,
    pub reserve_factor: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LoadCaseSummary {
    pub name: String,
    /// `None` if the case cannot be calculated, see `error`.
    pub critical: Option<CriticalPly>,
    /// Whether the case has transverse forces.
    pub has_shear: bool,
    /// `None` without transverse forces or strengths.
    pub shear: Option<CriticalShear>,
    /// The smaller one. `None` if one of the two checks is missing: then
    /// nothing is known about the whole case. Infinite, `null` in JSON as well,
    /// if nothing is loaded; `unloaded` says so.
    pub reserve_factor: Option<f64>,
    pub unloaded: bool,
    pub error: Option<DetailError>,
    pub notes: Vec<DetailNote>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct LoadCasesResult {
    /// In the order of the request.
    pub cases: Vec<LoadCaseSummary>,
    /// Index of the case with the smallest reserve factor among those that
    /// have one.
    pub critical: Option<usize>,
    /// Whether a case has none, so that `critical` need not be the worst.
    pub incomplete: bool,
}

pub fn overview(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    cases: &[LoadCase],
) -> LoadCasesResult {
    let cases: Vec<LoadCaseSummary> = cases.iter().map(|case| summary(laminate, materials, criteria, case)).collect();
    let mut critical: Option<(usize, f64)> = None;
    for (i, case) in cases.iter().enumerate() {
        let Some(factor) = case.reserve_factor else { continue };
        if critical.is_none_or(|(_, smallest)| factor < smallest) {
            critical = Some((i, factor));
        }
    }
    let incomplete = cases.iter().any(|case| case.reserve_factor.is_none());
    LoadCasesResult { cases, critical: critical.map(|(i, _)| i), incomplete }
}

fn summary(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    case: &LoadCase,
) -> LoadCaseSummary {
    let has_shear = !case.transverse.is_zero();
    let calculate = || -> Result<(StrengthResult, Option<InterlaminarResult>), DetailError> {
        let strength = calculate(laminate, materials, criteria, case)?;
        let shear = has_shear.then(|| interlaminar::calculate(laminate, materials, &case.transverse)).transpose()?;
        Ok((strength, shear))
    };
    let mut summary = LoadCaseSummary {
        name: case.name.clone(),
        critical: None,
        has_shear,
        shear: None,
        reserve_factor: None,
        unloaded: false,
        error: None,
        notes: Vec::new(),
    };
    match calculate() {
        Err(error) => summary.error = Some(error),
        Ok((strength, shear)) => {
            summary.notes = strength.notes;
            if let Some(ply) = shear.as_ref().and_then(|s| s.critical.map(|i| &s.plies[i])) {
                summary.shear = ply.reserve_factor.map(|reserve_factor| CriticalShear { layer_number: ply.layer_number, reserve_factor });
            }
            let factor = smallest_reserve_factor(&strength.layers, shear.as_ref());
            summary.reserve_factor = (!factor.is_nan()).then_some(factor);
            summary.unloaded = summary.reserve_factor == Some(f64::INFINITY);
            summary.critical = Some(strength.critical);
        }
    }
    summary
}
