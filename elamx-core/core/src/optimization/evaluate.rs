//! What a candidate stack is worth: the constraints of a search, prepared once
//! and asked thousands of times.

use super::{Candidate, Constraint, OptimizationError, OptimizationInput};
use crate::clt::pressure_vessel::PressureVesselError;
use crate::clt::{
    calculate_pressure_vessel, determine_values, get_layer_results, get_layer_results_keeping_hygrothermal, get_layer_results_with_middle,
    CltLaminate, Loads, PressureVesselInput,
};
use crate::detail::{interlaminar, strength::smallest_reserve_factor};
use crate::failure::CriterionRegistry;
use crate::model::{Laminate, Layer, Material};
use crate::plate::{
    bound, BucklingError, BucklingInput, BucklingProblem, DeformationError, DeformationProblem,
};
use serde::Serialize;
use std::collections::HashMap;

/// How far a search has got. Handed to the caller after every laminate.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct OptimizationProgress {
    pub checked_laminates: usize,
    pub constraint_evaluations: usize,
    /// For the genetic search: the generation it is in, out of how many.
    pub generation: Option<(usize, usize)>,
    /// Plies of the stacks looked at right now, mirroring included.
    pub layer_count: usize,
    /// The best stack so far. It need not carry the load yet.
    pub best: Option<Candidate>,
}

/// Told about the progress; `false` ends the search with
/// [`OptimizationError::Cancelled`]. The progress is made only when asked for,
/// because it is offered after every single laminate.
pub type Monitor<'a> = dyn FnMut(&dyn Fn() -> OptimizationProgress) -> bool + 'a;

/// A ply of a candidate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Ply {
    Angle(f64),
    /// See [`super::todoroki`].
    Super,
    /// Stiffer than the real ply at any allowed angle - see
    /// [`crate::plate::bound`].
    Stiffest,
}

const SUPER_ID: &str = "__superlayer";
const STIFFEST_ID: &str = "__stiffest";

/// A constraint with everything done that does not depend on the laminate.
enum Prepared<'a> {
    /// Nothing can violate it: no load, or no limit.
    Always,
    Clt(&'a Constraint),
    Buckling { plate: Box<Plate<'a>>, bounded: bool },
    Deformation { problem: Box<DeformationProblem<'a>>, limit: f64 },
    PressureVessel(&'a PressureVesselInput),
    Tube(&'a PressureVesselInput),
}

/// Terms per direction that sort out most laminates.
const FEW_TERMS: usize = 8;

/// A plate that must not buckle.
struct Plate<'a> {
    problem: BucklingProblem<'a>,
    /// The same with few terms, a fraction of the work. More terms only add
    /// functions, so the load factor can only fall: what buckles here buckles
    /// with all terms too.
    coarse: Option<BucklingProblem<'a>>,
}

impl<'a> Plate<'a> {
    fn new(input: &'a BucklingInput) -> Result<Self, BucklingError> {
        let problem = BucklingProblem::new(input)?;
        let (m, n) = (input.m.min(FEW_TERMS), input.n.min(FEW_TERMS));
        // With hardly more terms the second look would cost as much as it saves.
        let coarse = if input.m * input.n >= 2 * m * n { BucklingProblem::with_terms(input, m, n).ok() } else { None };
        Ok(Plate { problem, coarse })
    }

    /// Whether the plate buckles below `factor` times its load, as far as a
    /// quick look can tell.
    fn surely_buckles_below(&self, laminate: &CltLaminate, factor: f64) -> bool {
        let problem = self.coarse.as_ref().unwrap_or(&self.problem);
        matches!(problem.withstands(laminate, factor), Ok(false))
    }

    /// Whether the plate buckles below `factor` times its load.
    fn buckles_below(&self, laminate: &CltLaminate, factor: f64) -> bool {
        self.surely_buckles_below(laminate, factor)
            || (self.coarse.is_some() && matches!(self.problem.withstands(laminate, factor), Ok(false)))
    }
}

pub(super) struct Evaluator<'a, 'm> {
    pub input: &'a OptimizationInput,
    pub symmetric: bool,
    criteria: &'a CriterionRegistry,
    catalogue: HashMap<String, Material>,
    constraints: Vec<Prepared<'a>>,
    monitor: &'m mut Monitor<'m>,
    pub checked: usize,
    pub evaluations: usize,
    pub generation: Option<(usize, usize)>,
    /// Laminates actually calculated, bounds included - what the budget
    /// limits. `checked` counts as eLamX does.
    work: usize,
    budget: usize,
    /// Stored angles and reserve factor of the best stack so far.
    pub best: Option<(Vec<f64>, f64)>,
    /// Calculate every reserve factor exactly, needed or not.
    #[cfg(test)]
    pub thorough: bool,
}

impl<'a, 'm> Evaluator<'a, 'm> {
    pub fn new(
        input: &'a OptimizationInput,
        materials: &HashMap<String, Material>,
        criteria: &'a CriterionRegistry,
        symmetric: bool,
        budget: usize,
        monitor: &'m mut Monitor<'m>,
    ) -> Result<Self, OptimizationError> {
        super::check(input, materials, criteria)?;
        let constraints: Vec<Prepared> = input.constraints.iter().map(prepare).collect::<Result<_, _>>()?;
        let real = &materials[&input.material_id];
        let mut catalogue = HashMap::from([
            (input.material_id.clone(), real.clone()),
            (SUPER_ID.to_string(), super::super_material(real)),
        ]);
        if let Some(stiffest) = bound::stiffest_material(real, &input.angles) {
            catalogue.insert(STIFFEST_ID.to_string(), stiffest);
        }
        Ok(Evaluator {
            input,
            symmetric: symmetric || input.symmetric || input.constraints.iter().any(Constraint::needs_symmetric_laminate),
            criteria,
            catalogue,
            constraints,
            monitor,
            checked: 0,
            evaluations: 0,
            generation: None,
            work: 0,
            budget,
            best: None,
            #[cfg(test)]
            thorough: false,
        })
    }

    /// Plies of the whole stack for this many stored ones.
    pub fn layer_count(&self, stored: usize) -> usize {
        total_layers(stored, self.symmetric)
    }

    /// The smallest reserve factor over all constraints, 0 where one is not
    /// defined. As soon as it is not above `enough`, the constraints left are
    /// skipped: the caller knows a better laminate. The result is then not above
    /// `enough` either, but not exact. With infinity nothing is calculated.
    pub fn reserve_factor(&mut self, plies: &[Ply], enough: f64) -> Result<f64, OptimizationError> {
        #[cfg(test)]
        let enough = if self.thorough { f64::NEG_INFINITY } else { enough };
        if enough == f64::INFINITY {
            return Ok(enough);
        }
        self.account(plies.len())?;
        let Ok(clt) = CltLaminate::new(&self.laminate(plies), &self.catalogue) else {
            return Ok(0.0);
        };
        let mut worst = f64::INFINITY;
        for constraint in &self.constraints {
            self.evaluations += 1;
            match constraint.reserve_factor(&clt, &self.catalogue, self.criteria, enough) {
                Some(value) if !value.is_nan() => worst = worst.min(value),
                _ => return Ok(0.0),
            }
            if worst <= enough {
                break;
            }
        }
        Ok(worst)
    }

    pub fn reserve_factor_of(&mut self, angles: &[f64], enough: f64) -> Result<f64, OptimizationError> {
        let plies: Vec<Ply> = angles.iter().map(|a| Ply::Angle(*a)).collect();
        self.reserve_factor(&plies, enough)
    }

    /// Whether a stack that begins with `begin` and has `further` plies more can
    /// reach `required`.
    pub fn can_reach(&mut self, begin: &[f64], further: usize, required: f64) -> Result<bool, OptimizationError> {
        let bounded = |c: &Prepared| matches!(c, Prepared::Buckling { bounded: true, .. });
        if !self.catalogue.contains_key(STIFFEST_ID) || !self.constraints.iter().any(bounded) {
            return Ok(true);
        }
        let mut plies: Vec<Ply> = begin.iter().map(|a| Ply::Angle(*a)).collect();
        plies.resize(begin.len() + further, Ply::Stiffest);
        self.account(plies.len())?;
        let Ok(clt) = CltLaminate::new(&self.laminate(&plies), &self.catalogue) else {
            return Ok(true);
        };
        for constraint in self.constraints.iter().filter(|c| bounded(c)) {
            let Prepared::Buckling { plate, .. } = constraint else { continue };
            // Room for rounding: equally good laminates are never left out.
            if plate.buckles_below(&clt, required / (1.0 + 1.0e-6)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Remembers a stack for the progress, if it is the best so far: one that
    /// carries the load before one that does not, then fewer plies, then more
    /// margin.
    pub fn offer(&mut self, angles: &[f64], reserve_factor: f64) {
        let better = self.best.as_ref().is_none_or(|(best, factor)| match (reserve_factor >= 1.0, *factor >= 1.0) {
            (true, false) => true,
            (false, true) => false,
            (true, true) if angles.len() != best.len() => angles.len() < best.len(),
            _ => reserve_factor > *factor,
        });
        if better {
            self.best = Some((angles.to_vec(), reserve_factor));
        }
    }

    pub fn candidate(&self, angles: &[f64], reserve_factor: f64) -> Candidate {
        candidate(angles, reserve_factor, self.symmetric, self.input.thickness)
    }

    fn account(&mut self, stored: usize) -> Result<(), OptimizationError> {
        if self.work >= self.budget {
            return Err(OptimizationError::BudgetSpent { checked: self.work });
        }
        self.work += 1;
        let (checked, evaluations, generation) = (self.checked, self.evaluations, self.generation);
        let (symmetric, thickness, best) = (self.symmetric, self.input.thickness, &self.best);
        let progress = || OptimizationProgress {
            checked_laminates: checked,
            constraint_evaluations: evaluations,
            generation,
            layer_count: total_layers(stored, symmetric),
            best: best.as_ref().map(|(angles, factor)| candidate(angles, *factor, symmetric, thickness)),
        };
        if (self.monitor)(&progress) {
            Ok(())
        } else {
            Err(OptimizationError::Cancelled)
        }
    }

    fn laminate(&self, plies: &[Ply]) -> Laminate {
        let mut laminate = Laminate::new("opt", "opt");
        laminate.symmetric = self.symmetric;
        laminate.layers = plies
            .iter()
            .map(|ply| {
                let (material, angle) = match ply {
                    Ply::Angle(angle) => (self.input.material_id.as_str(), *angle),
                    Ply::Super => (SUPER_ID, 0.0),
                    Ply::Stiffest => (STIFFEST_ID, 0.0),
                };
                let mut layer = Layer::new("", "", material, angle, self.input.thickness);
                if let Ply::Angle(_) = ply {
                    layer.criterion_id = Some(self.input.criterion_id.clone());
                    layer.extra_criteria = self.input.extra_criteria.clone();
                } else {
                    // The criterion has to be one that reads the isotropic
                    // strengths the ply was given.
                    layer.criterion_id = Some(crate::failure::MAX_STRESS_ID.to_string());
                }
                layer
            })
            .collect();
        laminate
    }
}

fn total_layers(stored: usize, symmetric: bool) -> usize {
    if symmetric { 2 * stored } else { stored }
}

fn candidate(angles: &[f64], reserve_factor: f64, symmetric: bool, thickness: f64) -> Candidate {
    let layer_count = total_layers(angles.len(), symmetric);
    Candidate {
        angles: angles.to_vec(),
        symmetric,
        layer_count,
        min_reserve_factor: reserve_factor,
        thickness: thickness * layer_count as f64,
    }
}

fn prepare(constraint: &Constraint) -> Result<Prepared<'_>, OptimizationError> {
    let refuse = |message: String| OptimizationError::BadConstraint { message };
    match constraint {
        Constraint::Clt { .. } => Ok(Prepared::Clt(constraint)),
        Constraint::PressureVessel { input } if input.is_tube() => Err(refuse(PressureVesselError::IsTube.to_string())),
        Constraint::PressureVessel { input } => Ok(Prepared::PressureVessel(input)),
        // Without a length there would be the strength only.
        Constraint::Tube { input } if input.length.is_none() => Err(refuse("the length of the tube is missing".into())),
        Constraint::Tube { input } => Ok(Prepared::Tube(input)),
        Constraint::Buckling { input } => match Plate::new(input) {
            Ok(plate) => Ok(Prepared::Buckling { plate: Box::new(plate), bounded: bound::applies(input) }),
            // Without a load nothing buckles.
            Err(BucklingError::NoLoad) => Ok(Prepared::Always),
            Err(e) => Err(refuse(e.to_string())),
        },
        Constraint::Deformation { input } => {
            // No limit set is no constraint, not a limit of zero.
            if input.max_displacement_z <= 0.0 {
                return Ok(Prepared::Always);
            }
            if !input.max_displacement_z.is_finite() {
                return Err(refuse("the allowed deflection is not a finite number".into()));
            }
            match DeformationProblem::new(input) {
                Ok(problem) => Ok(Prepared::Deformation { problem: Box::new(problem), limit: input.max_displacement_z }),
                Err(DeformationError::NoLoad) => Ok(Prepared::Always),
                Err(e) => Err(refuse(e.to_string())),
            }
        }
    }
}

impl Prepared<'_> {
    /// A reserve factor below `enough` need not be exact.
    fn reserve_factor(
        &self,
        laminate: &CltLaminate,
        materials: &HashMap<String, Material>,
        criteria: &CriterionRegistry,
        enough: f64,
    ) -> Option<f64> {
        match self {
            Prepared::Always => Some(f64::INFINITY),
            Prepared::Clt(Constraint::Clt { loads, strains, use_strain, keep_hygrothermal_constant, transverse }) => {
                let (mut loads, mut strains): (Loads, _) = (*loads, *strains);
                determine_values(laminate, &mut loads, &mut strains, use_strain);
                let results = if *keep_hygrothermal_constant {
                    get_layer_results_keeping_hygrothermal(laminate, &loads, &strains, use_strain, materials, criteria)
                } else {
                    get_layer_results(laminate, &loads, &strains, materials, criteria)
                };
                let surfaces = smallest_reserve_factor(&results.ok()?, None);
                // Most stacks are out already; only the others are worth more.
                if surfaces.is_nan() || surfaces <= enough {
                    return Some(surfaces);
                }
                let keep = *keep_hygrothermal_constant;
                let all = get_layer_results_with_middle(laminate, &loads, &strains, use_strain, keep, materials, criteria).ok()?;
                let shear = (!transverse.is_zero()).then(|| interlaminar::calculate(laminate, materials, transverse)).transpose().ok()?;
                let plies = smallest_reserve_factor(&all, None);
                let factor = smallest_reserve_factor(&all, shear.as_ref());
                Some(if factor < plies { twelve_digits(factor) } else { factor })
            }
            Prepared::Clt(_) => unreachable!("prepared from a strength constraint only"),
            Prepared::Buckling { plate, .. } => {
                // What passes is hardly ever worse with all terms, so it goes
                // straight on to the exact value.
                if plate.surely_buckles_below(laminate, enough * (1.0 - 1.0e-9)) {
                    return Some(enough);
                }
                let factor = plate.problem.critical_factor(laminate).ok()?;
                // A plate with no positive eigenvalue cannot buckle under this
                // load at all.
                Some(factor.map_or(f64::INFINITY, twelve_digits))
            }
            Prepared::Deformation { problem, limit } => {
                let result = problem.calculate(laminate).ok()?;
                let peak = result.max_deflection.abs().max(result.min_deflection.abs());
                Some(limit / peak)
            }
            Prepared::PressureVessel(input) => {
                Some(smallest_reserve_factor(&calculate_pressure_vessel(laminate, materials, criteria, input).ok()?.layer_results, None))
            }
            Prepared::Tube(input) => {
                Some(crate::detail::tube::calculate(laminate, materials, criteria, input).ok()?.reserve_factor)
            }
        }
    }
}

/// Equivalent laminates, say with the signs of the angles exchanged, shall be
/// exactly equally good. Otherwise rounding decides which one a search picks.
fn twelve_digits(value: f64) -> f64 {
    format!("{value:.11e}").parse().unwrap_or(value)
}

impl Constraint {
    /// The reserve factor this constraint gives a laminate, `None` if it cannot
    /// be evaluated on it.
    pub fn reserve_factor(
        &self,
        laminate: &CltLaminate,
        materials: &HashMap<String, Material>,
        criteria: &CriterionRegistry,
    ) -> Option<f64> {
        prepare(self).ok()?.reserve_factor(laminate, materials, criteria, f64::NEG_INFINITY).filter(|v| !v.is_nan())
    }
}
