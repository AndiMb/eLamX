//! Finding a stacking sequence instead of checking one.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Optimzation/ and
//! eLamX2/AdditionalOptimizers/
//!
//! Every other module in this crate answers "what does this laminate do?".
//! This one answers "which laminate would do?", and that is a different kind
//! of thing: a search over stacking sequences, with the other modules as its
//! constraints.
//!
//! The shape is simple enough to state in a sentence. A candidate is a list of
//! ply angles drawn from an allowed set, all of one material and one
//! thickness. A constraint turns a candidate into a reserve factor - the CLT
//! one takes the worst ply under a load case, the buckling one the smallest
//! positive eigenvalue, the deformation one the allowable deflection over the
//! actual. A candidate is acceptable when the SMALLEST reserve factor over all
//! its constraints reaches 1, and the search wants the thinnest such stack.
//!
//! What is deliberately not here is a cost function over stiffness or weight.
//! eLamX optimises for ply count and nothing else, which is the right question
//! when every ply is the same material and thickness - and it is why the
//! search can stop the moment a stack passes rather than having to explore
//! past it.

use serde::{Deserialize, Serialize};

mod evaluate;
mod genetic;
mod search;

pub use evaluate::{Monitor, OptimizationProgress};
pub use genetic::GeneticParameters;

use crate::clt::{Loads, PressureVesselInput, Strains};
use crate::detail::interlaminar::TransverseForces;
use crate::failure::CriterionRegistry;
use crate::model::{Material, R13, R23};
use crate::plate::{BucklingInput, DeformationInput};
use evaluate::Evaluator;
use std::collections::HashMap;

/// One requirement the stack has to meet.
///
/// In the Java this is the `MinimalReserveFactorCalculator` interface, with an
/// implementation living in each analysis module. Here it is an enum, for the
/// reason every other service-turned-enum in this crate gives: the set is
/// fixed, it has to survive JSON, and a reader should be able to see what the
/// alternatives are.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Constraint {
    /// A load case the laminate has to carry: the reserve factor is the worst
    /// place in any ply: the surfaces, the middle, and with transverse forces
    /// the shear between the plies.
    Clt {
        loads: Loads,
        /// The strains prescribed where `use_strain` says so.
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<Strains>"))]
        strains: Strains,
        /// Per degree of freedom: `true` prescribes the strain, `false` the load.
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<[bool; 6]>"))]
        use_strain: [bool; 6],
        /// Whether the reserve factor applies to the mechanical loads only.
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<bool>"))]
        keep_hygrothermal_constant: bool,
        /// With them the shear between the plies counts as well.
        #[serde(default, skip_serializing_if = "TransverseForces::is_zero")]
        #[cfg_attr(feature = "ts", ts(optional, as = "Option<TransverseForces>"))]
        transverse: TransverseForces,
    },
    /// A plate cut from the laminate has to not buckle under its load: the
    /// reserve factor is the smallest positive eigenvalue.
    Buckling { input: BucklingInput },
    /// A plate cut from the laminate has to stay within an allowable
    /// deflection: the reserve factor is that allowable over the actual.
    Deformation { input: DeformationInput },
    /// The laminate has to hold as the wall of a pressure vessel: the reserve
    /// factor is the worst ply's under the boiler formula's load.
    PressureVessel { input: PressureVesselInput },
    /// The laminate has to hold as the wall of a tube under all its loads,
    /// buckling included, for which the length is needed.
    Tube { input: PressureVesselInput },
}

impl Constraint {
    /// Whether this constraint can only be evaluated on a symmetric stack.
    ///
    /// Buckling and deformation solve on the D matrix and want no B matrix
    /// under them, so eLamX forces the whole search symmetric as soon as one
    /// of them is present - not as an option but as a consequence.
    pub fn needs_symmetric_laminate(&self) -> bool {
        match self {
            Constraint::Clt { .. } | Constraint::PressureVessel { .. } | Constraint::Tube { .. } => false,
            Constraint::Buckling { .. } | Constraint::Deformation { .. } => true,
        }
    }
}

/// Everything the search needs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct OptimizationInput {
    /// The ply angles the search may choose from, in degrees.
    pub angles: Vec<f64>,
    /// The thickness of one ply, in mm. Every ply has it - that is what makes
    /// "thinnest" the same question as "fewest plies".
    pub thickness: f64,
    pub material_id: String,
    pub criterion_id: String,
    /// Criteria every candidate ply is checked against besides
    /// `criterion_id`; a ply's reserve factor is the minimum over all of them.
    /// Kept beside `criterion_id` rather than folded into one list, like
    /// `model::Layer::extra_criteria`, so stored inputs read unchanged.
    #[serde(default)]
    pub extra_criteria: Vec<String>,
    pub constraints: Vec<Constraint>,
    /// Whether the stack must be symmetric. Forced on by a constraint that
    /// needs it, whatever this says.
    pub symmetric: bool,
    /// How many plies the search may add before giving up.
    ///
    /// Not in the original, which loops until the reserve factor reaches 1 and
    /// therefore never returns on a load no stack of these angles can carry.
    pub max_layers: usize,
    /// How many of the best stacks to report in `candidates` (F4.4); `None`
    /// is one. Not in the file format - the web keeps it as a setting.
    ///
    /// The best stack is the same whatever this says. Only branch and bound
    /// works longer for more: a branch may be left out only when it cannot
    /// hold one of the stacks asked for.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub n_candidates: Option<usize>,
}

impl Default for OptimizationInput {
    fn default() -> Self {
        OptimizationInput {
            // eLamX's own default set.
            angles: vec![0.0, 45.0, -45.0, 90.0],
            thickness: 0.125,
            material_id: String::new(),
            criterion_id: String::new(),
            extra_criteria: Vec::new(),
            constraints: Vec::new(),
            symmetric: false,
            max_layers: 200,
            n_candidates: None,
        }
    }
}

impl OptimizationInput {
    fn candidate_count(&self) -> usize {
        self.n_candidates.unwrap_or(1).max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct OptimizationResult {
    /// The STORED stacking sequence, in degrees, outside in.
    ///
    /// Stored, not total: when the search is symmetric this is half the stack,
    /// the way a symmetric laminate is written down and the way eLamX keeps
    /// it. `[-45/45/45]` with `symmetric` set is six plies, not three - which
    /// is also why each step of a symmetric search adds two.
    pub angles: Vec<f64>,
    /// Whether the sequence above is mirrored to make the stack.
    pub symmetric: bool,
    /// Plies in the whole stack, mirroring included.
    pub layer_count: usize,
    /// Its smallest reserve factor over all constraints - at or just above 1
    /// when the search succeeded.
    pub min_reserve_factor: f64,
    /// Total laminate thickness, in mm - the whole stack, not the stored half.
    pub thickness: f64,
    /// How many candidates were built and evaluated. The honest measure of
    /// what the search cost.
    pub checked_laminates: usize,
    /// How many times a constraint was asked for a reserve factor.
    pub constraint_evaluations: usize,
    /// Whether the search reached a stack that carries the load.
    pub succeeded: bool,
    /// For the genetic search: the generation its answer last improved in.
    ///
    /// The number that says whether the run was long enough. If it is close to
    /// the generation count, the search was still finding things when it was
    /// stopped; if it is far below, it had settled. `None` for the searches
    /// that have no generations.
    #[serde(default)]
    pub last_improvement: Option<usize>,
    /// The best stacks found, best first and without duplicates - at most
    /// `n_candidates` of them, and the first is always the one above. Only
    /// stacks that carry the load.
    #[serde(default)]
    pub candidates: Vec<Candidate>,
}

/// One of the stacks a search reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct Candidate {
    /// The STORED sequence, as in `OptimizationResult::angles`.
    pub angles: Vec<f64>,
    pub symmetric: bool,
    pub layer_count: usize,
    pub min_reserve_factor: f64,
    pub thickness: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OptimizationError {
    /// No angles to choose from.
    NoAngles,
    /// No requirement to satisfy - every stack would do, including none.
    NoConstraints,
    /// A ply thickness of zero or less.
    NonPositiveThickness,
    /// The material the plies are made of is not in the catalogue.
    UnknownMaterial { id: String },
    /// The criterion, or one of the extra ones, does not exist.
    UnknownCriterion { id: String },
    /// An angle or the thickness is not a finite number.
    NotFinite,
    /// A requirement that cannot be evaluated on any stack, and why.
    BadConstraint { message: String },
    /// More than fits into the memory of a browser tab.
    TooLarge { what: &'static str, maximum: usize },
    /// A genetic search with no parents or no children.
    EmptyPopulation,
    /// The search spent its evaluation budget. Without a bound the number of
    /// stacks grows as `angles^layers`.
    BudgetSpent { checked: usize },
    /// The search hit `max_layers` without the stack carrying the load.
    ///
    /// Reported as a result rather than thrown, because the stack it got to is
    /// worth seeing - it says how far off the requirement is.
    Exhausted { layers: usize },
    /// More plies do not help: the reserve factor would stay below 1 even at a
    /// thousand.
    NotReachable { reserve_factor: f64, layers: usize },
    /// The caller ended the search.
    Cancelled,
}

/// Three decimals, or as many more as it takes not to read "1.000" for a
/// reserve factor just below 1.
fn below_one(reserve_factor: f64) -> String {
    (3..17).map(|digits| format!("{reserve_factor:.digits$}")).find(|text| !text.starts_with('1')).unwrap_or_else(|| reserve_factor.to_string())
}

impl std::fmt::Display for OptimizationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OptimizationError::NoAngles => {
                write!(f, "the search needs at least one ply angle to choose from")
            }
            OptimizationError::NoConstraints => write!(
                f,
                "the search needs at least one requirement - without one, the empty laminate is already optimal"
            ),
            OptimizationError::NonPositiveThickness => {
                write!(f, "the ply thickness must be positive")
            }
            OptimizationError::UnknownMaterial { id } => {
                write!(f, "material '{id}' is not in the catalogue")
            }
            OptimizationError::EmptyPopulation => {
                write!(f, "a genetic search needs at least one parent and one child")
            }
            OptimizationError::BudgetSpent { checked } => write!(
                f,
                "the search looked at {checked} stacking sequences without coming to an end - the number of sequences grows as angles^layers"
            ),
            OptimizationError::UnknownCriterion { id } => {
                write!(f, "failure criterion '{id}' does not exist")
            }
            OptimizationError::NotFinite => {
                write!(f, "the ply angles and the ply thickness must be finite numbers")
            }
            OptimizationError::BadConstraint { message } => {
                write!(f, "a requirement cannot be evaluated: {message}")
            }
            OptimizationError::NotReachable { reserve_factor, layers } => write!(
                f,
                "more plies do not help: with {layers} plies the reserve factor is {}, and it would stay below 1 even with 1000 plies",
                below_one(*reserve_factor)
            ),
            OptimizationError::TooLarge { what, maximum } => {
                write!(f, "too many {what}: at most {maximum} are possible")
            }
            OptimizationError::Cancelled => write!(f, "the search was cancelled"),
            OptimizationError::Exhausted { layers } => write!(
                f,
                "no stack of up to {layers} plies from these angles carries the load"
            ),
        }
    }
}

impl std::error::Error for OptimizationError {}

/// Which search to run.
#[derive(Debug, Clone, Copy)]
pub enum Method<'p> {
    Sequential,
    BranchAndBound,
    Todoroki,
    Genetic(&'p GeneticParameters),
}

/// Runs a search. `budget` limits how many laminates it may calculate,
/// `monitor` learns about its progress and can end it.
pub fn optimize(
    method: Method,
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    budget: usize,
    monitor: &mut Monitor,
) -> Result<OptimizationResult, OptimizationError> {
    let symmetric = matches!(method, Method::Todoroki);
    let mut search = Evaluator::new(input, materials, criteria, symmetric, budget, monitor)?;
    match method {
        Method::Sequential => {
            let (angles, factor) = search::sequential(&mut search)?;
            let candidate = search.candidate(&angles, factor);
            Ok(search::result(&search, vec![candidate]))
        }
        Method::BranchAndBound => search::branch_and_bound(&mut search),
        Method::Todoroki => search::todoroki(&mut search),
        Method::Genetic(parameters) => genetic::run(&mut search, parameters),
    }
}

/// The sequential decision approach.
/// Reference: eLamX2/.../optimization/sda/SequentialDecisionApproach.java
///
/// The simplest of eLamX's four optimisers: add a ply in the middle, try it at
/// every allowed angle, keep the angle that leaves the best worst-case reserve
/// factor, repeat until the stack carries the load.
///
/// It is greedy, so it is not guaranteed to find the thinnest stack - a ply
/// chosen early is never revisited. What it is guaranteed to do is terminate
/// in `angles * layers` constraint evaluations rather than `angles^layers`,
/// which is why it is the one to have when the answer is wanted now.
pub fn sequential_decision(
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<OptimizationResult, OptimizationError> {
    optimize(Method::Sequential, input, materials, criteria, usize::MAX, &mut |_| true)
}

/// Branch and bound: the true optimum among all stacking sequences.
/// Reference: eLamX2/.../additionaloptimizers/branchandbound/BranchAndBoundOptimizer.java
///
/// Goes through the ply counts in turn, each one depth first. With a buckling
/// constraint a branch is left out when even the stiffest imaginable plies
/// could not make it reach what is needed - see [`crate::plate::bound`]. Other
/// constraints have no such bound, so there it visits `angles^n` stacks to
/// reach depth n, and `budget` keeps that from being a promise the machine
/// cannot keep.
pub fn exhaustive(
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    budget: usize,
) -> Result<OptimizationResult, OptimizationError> {
    optimize(Method::BranchAndBound, input, materials, criteria, budget, &mut |_| true)
}

/// Todoroki's approach: bound the ply count first, then fill it in.
/// Reference: eLamX2/.../additionaloptimizers/todoroki/TodorokiOptimizer.java
///
/// A **super layer** is a ply that does not exist: isotropic, as stiff in
/// every direction as a real ply is along its fibres, and as strong in every
/// direction as the real ply is at its best. No real ply can beat it anywhere,
/// so a stack of `n` super layers that still fails proves that no real stack
/// of `n` plies can pass. Growing super layers until the stack passes
/// therefore gives a hard LOWER bound on the ply count.
///
/// Then the super layers are replaced by real plies one at a time, outside in,
/// keeping every partial stack that still passes. When the last super layer is
/// gone, what survives is a set of real stacks at the smallest count that can
/// work, and the best of them is the answer. If the survivors ever run out, the
/// count was too optimistic and another super layer is added.
///
/// eLamX marks this optimiser symmetric-only, and so is this.
pub fn todoroki(
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    budget: usize,
) -> Result<OptimizationResult, OptimizationError> {
    optimize(Method::Todoroki, input, materials, criteria, budget, &mut |_| true)
}

/// The genetic search, see [`GeneticParameters`].
/// Reference: eLamX2/.../optimization/hauffe/HauffeOptimizer.java and GEP.java
///
/// The sequential search gives it a first parent and an upper bound on the ply
/// count, and a stack of super layers gives it a lower one (the same super
/// layer [`todoroki`] uses). The population then works between those, and
/// every time it finds something thinner it rebuilds itself around it.
///
/// It is the only one of the four that can return a different answer to the
/// same question, which is why the seed is an input here and is not in the
/// original.
pub fn genetic(
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    parameters: &GeneticParameters,
    budget: usize,
) -> Result<OptimizationResult, OptimizationError> {
    optimize(Method::Genetic(parameters), input, materials, criteria, budget, &mut |_| true)
}

/// The ply no real ply can beat.
///
/// Isotropic at the real ply's fibre-direction stiffness, with Poisson's ratio
/// zero, and as strong in every direction as the real ply is at its strongest.
/// The shear strength is `2R/3` - and that one is eLamX's own note: "ACHTUNG:
/// Der Schubwert ist durch reine Versuche bestimmt", determined by trial. It
/// is the one number in the bound that is not an argument, so a super layer is
/// a near-bound rather than a proven one where shear governs.
fn super_material(real: &Material) -> Material {
    let e = real.e_par;
    let mut m = Material::new("__superlayer", "Superlayer", e, e, 0.0, e / 2.0, 0.0);
    let r = real.r_par_ten.max(real.r_par_com);
    m.r_par_ten = r;
    m.set_r_par_com(r);
    m.r_nor_ten = r;
    m.set_r_nor_com(r);
    m.set_r_shear(2.0 * r / 3.0);
    for key in [R13, R23] {
        m.additional_values.insert(key.to_string(), r);
    }
    m
}

/// The guards every optimiser shares.
fn check(
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<(), OptimizationError> {
    if input.angles.is_empty() {
        return Err(OptimizationError::NoAngles);
    }
    if input.constraints.is_empty() {
        return Err(OptimizationError::NoConstraints);
    }
    if input.thickness <= 0.0 {
        return Err(OptimizationError::NonPositiveThickness);
    }
    if !input.thickness.is_finite() || !input.angles.iter().all(|a| a.is_finite()) {
        return Err(OptimizationError::NotFinite);
    }
    if !materials.contains_key(&input.material_id) {
        return Err(OptimizationError::UnknownMaterial { id: input.material_id.clone() });
    }
    for id in std::iter::once(&input.criterion_id).chain(&input.extra_criteria) {
        if !criteria.contains_key(id) {
            return Err(OptimizationError::UnknownCriterion { id: id.clone() });
        }
    }
    let sheared = |c: &Constraint| matches!(c, Constraint::Clt { transverse, .. } if !transverse.is_zero());
    let material = &materials[&input.material_id];
    let given = |key: &str| material.additional_values.get(key).is_some_and(|r| *r > 0.0);
    if input.constraints.iter().any(sheared) && !(given(R13) && given(R23)) {
        let message = format!("the transverse forces need the interlaminar shear strengths R13 and R23 of '{}'", material.name);
        return Err(OptimizationError::BadConstraint { message });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clt::CltLaminate;
    use crate::model::{Laminate, Layer};
    use crate::plate::{BoundaryCondition, DMatrixKind};
    use crate::failure::default_criterion_registry;

    fn carbon() -> HashMap<String, Material> {
        let mut material =
            Material::new("cfk", "CFK", 141_000.0, 9_340.0, 0.35, 4_500.0, 1.7e-9);
        material.r_par_ten = 2000.0;
        material.set_r_par_com(1200.0);
        material.r_nor_ten = 50.0;
        material.set_r_nor_com(150.0);
        material.set_r_shear(70.0);
        let mut materials = HashMap::new();
        materials.insert("cfk".to_string(), material);
        materials
    }

    fn load_case(loads: Loads) -> Constraint {
        Constraint::Clt {
            loads,
            strains: Strains::default(),
            use_strain: [false; 6],
            keep_hygrothermal_constant: false,
            transverse: TransverseForces::default(),
        }
    }

    /// The stack as the searches build it.
    fn build(
        angles: &[f64],
        input: &OptimizationInput,
        materials: &HashMap<String, Material>,
        symmetric: bool,
    ) -> Option<CltLaminate> {
        let mut laminate = Laminate::new("opt", "opt");
        laminate.symmetric = symmetric;
        for angle in angles {
            let mut layer = Layer::new("", "", &input.material_id, *angle, input.thickness);
            layer.criterion_id = Some(input.criterion_id.clone());
            layer.extra_criteria = input.extra_criteria.clone();
            laminate.layers.push(layer);
        }
        CltLaminate::new(&laminate, materials).ok()
    }

    fn worst_case(
        angles: &[f64],
        input: &OptimizationInput,
        materials: &HashMap<String, Material>,
        symmetric: bool,
    ) -> f64 {
        let clt = build(angles, input, materials, symmetric).unwrap();
        input
            .constraints
            .iter()
            .map(|c| c.reserve_factor(&clt, materials, &default_criterion_registry()).unwrap())
            .fold(f64::INFINITY, f64::min)
    }

    fn base(constraints: Vec<Constraint>) -> OptimizationInput {
        OptimizationInput {
            material_id: "cfk".to_string(),
            criterion_id: "max_stress".to_string(),
            constraints,
            ..Default::default()
        }
    }

    fn run(input: &OptimizationInput) -> Result<OptimizationResult, OptimizationError> {
        sequential_decision(input, &carbon(), &default_criterion_registry())
    }

    fn loads(n_x: f64, n_y: f64, n_xy: f64) -> Loads {
        Loads { n_x, n_y, n_xy, ..Default::default() }
    }

    /// Pulled along x and nothing else, the search has one sensible answer:
    /// put every fibre along x. Nothing in the code says so - the angles are
    /// all offered at every step and the criterion decides - which is what
    /// makes this a check on the search rather than on a table.
    #[test]
    fn a_stack_pulled_along_x_comes_out_all_zero_degrees() {
        let result = run(&base(vec![load_case(loads(400.0, 0.0, 0.0))])).unwrap();

        assert!(result.succeeded);
        assert!(result.angles.iter().all(|a| *a == 0.0), "{:?}", result.angles);
        assert!(result.min_reserve_factor >= 1.0);
        // And only just: a greedy search stops at the first stack that carries
        // the load, so one ply fewer must not.
        let thinner = OptimizationInput {
            max_layers: result.angles.len() - 1,
            ..base(vec![load_case(loads(400.0, 0.0, 0.0))])
        };
        assert!(matches!(run(&thinner), Err(OptimizationError::Exhausted { .. })));
    }

    /// Pure shear is carried by fibres at 45 degrees, so that is what comes
    /// out - and the pair, not one of them twice, because the criterion sees
    /// the sign of the shear.
    #[test]
    fn pure_shear_comes_out_at_forty_five_degrees() {
        let result = run(&base(vec![load_case(loads(0.0, 0.0, 200.0))])).unwrap();

        assert!(result.succeeded);
        assert!(
            result.angles.iter().all(|a| a.abs() == 45.0),
            "{:?}",
            result.angles
        );
    }

    /// Twice the load needs more plies. Not exactly twice - the reserve factor
    /// is not linear in the ply count once the stack starts carrying the load
    /// in more than one direction - but more, and monotonically so.
    #[test]
    fn a_bigger_load_needs_a_thicker_stack() {
        let mut previous = 0;
        for load in [200.0, 400.0, 800.0, 1600.0] {
            let result = run(&base(vec![load_case(loads(load, 0.0, 0.0))])).unwrap();
            assert!(
                result.angles.len() > previous,
                "{load} N/mm: {} Lagen nach {previous}",
                result.angles.len()
            );
            assert_eq!(result.thickness, 0.125 * result.layer_count as f64);
            assert_eq!(result.layer_count, result.angles.len(), "unsymmetrisch: kein Spiegeln");
            previous = result.angles.len();
        }
    }

    /// Two load cases at once: the stack has to carry both, so it comes out
    /// thicker than either alone and mixes the angles they each want.
    #[test]
    fn two_load_cases_produce_a_stack_that_carries_both() {
        let along = run(&base(vec![load_case(loads(400.0, 0.0, 0.0))])).unwrap();
        let across = run(&base(vec![load_case(loads(0.0, 400.0, 0.0))])).unwrap();
        let both = run(&base(vec![
            load_case(loads(400.0, 0.0, 0.0)),
            load_case(loads(0.0, 400.0, 0.0)),
        ]))
        .unwrap();

        assert!(both.angles.len() > along.angles.len());
        assert!(both.angles.len() > across.angles.len());
        // What it picks is NOT 0 and 90, which is what one expects before
        // looking: equal tension in both directions is carried best by plies
        // at 45 degrees, which take a share of each. That the greedy search
        // finds that rather than the obvious answer is the point of having it.
        assert!(both.angles.iter().all(|a| a.abs() == 45.0), "{:?}", both.angles);
        assert!(both.min_reserve_factor >= 1.0);
        // Both constraints were asked at every step, which is what the count
        // is for.
        assert!(both.constraint_evaluations >= 2 * both.checked_laminates);
    }

    /// A buckling constraint forces the stack symmetric whatever the input
    /// says - it solves on the D matrix and wants no B matrix under it.
    #[test]
    fn a_buckling_constraint_forces_a_symmetric_stack() {
        let buckling = Constraint::Buckling {
            input: BucklingInput {
                length: 300.0,
                width: 300.0,
                n_x: -1.0,
                bc_x: BoundaryCondition::SimplySimply,
                bc_y: BoundaryCondition::SimplySimply,
                m: 6,
                n: 6,
                ..Default::default()
            },
        };
        assert!(buckling.needs_symmetric_laminate());

        let result = run(&OptimizationInput {
            max_layers: 40,
            ..base(vec![buckling])
        })
        .unwrap();
        assert!(result.succeeded);
        assert!(result.symmetric, "eine Beulbedingung erzwingt Symmetrie");
        // The stored sequence is HALF the stack - a symmetric search adds two
        // plies per step, which is what the layer count has to show.
        assert_eq!(result.layer_count, 2 * result.angles.len());
        assert_eq!(result.thickness, 0.125 * result.layer_count as f64);
    }

    /// A deflection limit is a constraint like any other, and no limit is no
    /// constraint - not a limit of zero, which would be unsatisfiable.
    #[test]
    fn an_unset_deflection_limit_constrains_nothing() {
        let unset = Constraint::Deformation { input: DeformationInput::default() };
        let materials = carbon();
        let criteria = default_criterion_registry();
        let laminate = build(
            &[0.0, 90.0, 90.0, 0.0],
            &base(vec![unset.clone()]),
            &materials,
            true,
        )
        .unwrap();
        assert_eq!(unset.reserve_factor(&laminate, &materials, &criteria), Some(f64::INFINITY));

        let limited = Constraint::Deformation {
            input: DeformationInput { max_displacement_z: 1.0, ..Default::default() },
        };
        let factor = limited.reserve_factor(&laminate, &materials, &criteria).unwrap();
        assert!(factor.is_finite() && factor > 0.0, "{factor}");
    }

    /// A limit that is only just met needs fewer plies than a strict one.
    #[test]
    fn a_stricter_deflection_limit_needs_more_plies() {
        let stack_for = |allowable: f64| {
            run(&OptimizationInput {
                max_layers: 60,
                ..base(vec![Constraint::Deformation {
                    input: DeformationInput {
                        max_displacement_z: allowable,
                        ..Default::default()
                    },
                }])
            })
            .unwrap()
            .angles
            .len()
        };
        assert!(stack_for(1.0) > stack_for(5.0));
    }

    /// The greedy search is what it says: a ply chosen early is never
    /// revisited, so the count it lands on is an upper bound and not
    /// necessarily the minimum. Worth stating in a test rather than only in a
    /// comment, because it is the property that distinguishes this optimiser
    /// from the three eLamX offers beside it.
    #[test]
    fn the_search_costs_angles_times_layers_and_no_more() {
        let result = run(&base(vec![load_case(loads(400.0, 0.0, 0.0))])).unwrap();
        let angles = 4;
        assert_eq!(result.checked_laminates, result.angles.len());
        assert_eq!(result.constraint_evaluations, angles * result.angles.len());
    }

    /// The exhaustive search looks at every order, so on a problem small
    /// enough for it to finish it cannot do worse than the greedy one.
    #[test]
    fn the_exhaustive_search_is_never_beaten_by_the_greedy_one() {
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        let greedy = run(&input).unwrap();
        let every =
            exhaustive(&input, &carbon(), &default_criterion_registry(), 100_000).unwrap();

        assert!(every.succeeded);
        assert!(every.layer_count <= greedy.layer_count, "{} vs {}", every.layer_count, greedy.layer_count);
        assert!(every.min_reserve_factor >= 1.0);
    }

    /// And it costs what it says it costs: `angles^n` at depth n, which is why
    /// it needs a budget and the greedy one does not.
    #[test]
    fn the_exhaustive_search_pays_angles_to_the_power_of_layers() {
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        let every =
            exhaustive(&input, &carbon(), &default_criterion_registry(), 100_000).unwrap();

        // Without a bound every level is fully enumerated, so the count is the
        // sum of a geometric series in the number of angles - behind the
        // sequential search, which comes first.
        let angles = input.angles.len();
        let greedy = run(&input).unwrap().checked_laminates;
        let expected: usize = greedy + (1..=every.angles.len()).map(|n| angles.pow(n as u32)).sum::<usize>();
        assert_eq!(every.checked_laminates, expected);

        // A budget below that stops rather than running on.
        assert!(matches!(
            exhaustive(&input, &carbon(), &default_criterion_registry(), 10),
            Err(OptimizationError::BudgetSpent { .. })
        ));
    }

    /// Todoroki bounds the ply count from below with super layers and from
    /// above with the greedy search, so what it returns sits between the two -
    /// and it is a real stack, not a fictitious one.
    #[test]
    fn todoroki_lands_between_its_two_bounds() {
        let input = OptimizationInput {
            symmetric: true,
            ..base(vec![load_case(loads(400.0, 0.0, 0.0))])
        };
        let greedy = run(&input).unwrap();
        let bounded = todoroki(&input, &carbon(), &default_criterion_registry(), 100_000).unwrap();

        assert!(bounded.succeeded);
        assert!(bounded.min_reserve_factor >= 1.0);
        assert!(
            bounded.layer_count <= greedy.layer_count,
            "{} vs {}",
            bounded.layer_count,
            greedy.layer_count
        );
        assert!(bounded.symmetric, "Todoroki ist nur symmetrisch definiert");
        // Every angle in the answer is one that was offered - no super layer
        // survived into the result.
        for angle in &bounded.angles {
            assert!(input.angles.contains(angle), "{angle} war nicht zur Wahl");
        }
    }

    /// The super layer is the bound, so it has to be at least as good as any
    /// real ply in every direction - otherwise the count it proves is not a
    /// bound at all.
    #[test]
    fn a_super_layer_beats_the_real_ply_it_stands_for() {
        let materials = carbon();
        let real = &materials["cfk"];
        let fake = super_material(real);

        // As stiff across as the real one is along, and isotropic.
        assert_eq!(fake.e_par, real.e_par);
        assert_eq!(fake.e_nor, real.e_par);
        assert!(fake.e_nor > real.e_nor);
        assert_eq!(fake.nue12, 0.0);

        // And as strong in every direction as the real one is at its best.
        let best = real.r_par_ten.max(real.r_par_com);
        for strength in [fake.r_par_ten, fake.r_par_com, fake.r_nor_ten, fake.r_nor_com] {
            assert_eq!(strength, best);
        }
        assert!(fake.r_nor_ten > real.r_nor_ten);
        // The shear value is the one eLamX arrived at by trial rather than by
        // argument - see `super_material`.
        assert_eq!(fake.r_shear, 2.0 * best / 3.0);
        assert!(fake.r_shear > real.r_shear);
    }

    /// All three searches agree that the same load needs about the same stack.
    /// They disagree about how hard they work for it, which is the whole
    /// reason there is more than one.
    #[test]
    fn the_three_searches_agree_on_the_answer_and_not_on_the_price() {
        let input = OptimizationInput {
            symmetric: true,
            ..base(vec![load_case(loads(600.0, 100.0, 0.0))])
        };
        let materials = carbon();
        let criteria = default_criterion_registry();

        let greedy = sequential_decision(&input, &materials, &criteria).unwrap();
        let every = exhaustive(&input, &materials, &criteria, 200_000).unwrap();
        let bounded = todoroki(&input, &materials, &criteria, 200_000).unwrap();

        for result in [&greedy, &every, &bounded] {
            assert!(result.succeeded);
            assert!(result.min_reserve_factor >= 1.0);
        }
        // The exhaustive one is optimal by construction; neither of the others
        // can beat it, and neither should be far off.
        assert!(every.layer_count <= greedy.layer_count);
        assert!(every.layer_count <= bounded.layer_count);
        assert!(greedy.layer_count <= every.layer_count + 4);

        // The prices, in constraint evaluations, are orders apart.
        assert!(every.constraint_evaluations > 10 * greedy.constraint_evaluations);
    }

    fn quick() -> GeneticParameters {
        // The original's population with a handful of generations: enough to
        // exercise every operator and the restart, fast enough for a test.
        GeneticParameters { max_generations: 25, ..Default::default() }
    }

    /// The genetic search finds a stack that carries the load, and does not do
    /// worse than the greedy one it starts from - it begins with that answer
    /// as its first parent and only replaces it with something better.
    #[test]
    fn the_genetic_search_never_does_worse_than_the_start_it_was_given() {
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        let materials = carbon();
        let criteria = default_criterion_registry();

        let greedy = sequential_decision(&input, &materials, &criteria).unwrap();
        let bred = genetic(&input, &materials, &criteria, &quick(), 200_000).unwrap();

        assert!(bred.succeeded);
        assert!(bred.min_reserve_factor >= 1.0);
        assert!(bred.layer_count <= greedy.layer_count, "{} vs {}", bred.layer_count, greedy.layer_count);
        for angle in &bred.angles {
            assert!(input.angles.contains(angle), "{angle} war nicht zur Wahl");
        }
    }

    /// **The same seed gives the same laminate.** The original calls
    /// `Math.random()` and therefore answers a different stack every time it
    /// is asked the same question; a search may be stochastic, a program
    /// should still be able to repeat itself.
    #[test]
    fn the_same_seed_gives_the_same_answer_and_a_different_one_does_not() {
        let input = base(vec![load_case(loads(500.0, 80.0, 0.0))]);
        let materials = carbon();
        let criteria = default_criterion_registry();

        let once = genetic(&input, &materials, &criteria, &quick(), 200_000).unwrap();
        let again = genetic(&input, &materials, &criteria, &quick(), 200_000).unwrap();
        assert_eq!(once, again, "derselbe Startwert muss dasselbe Laminat liefern");

        let elsewhere = genetic(
            &input,
            &materials,
            &criteria,
            &GeneticParameters { seed: 12345, ..quick() },
            200_000,
        )
        .unwrap();
        // A different seed is allowed to find the same stack - and on an easy
        // problem it will - but it must have walked a different path to it.
        assert!(
            elsewhere.checked_laminates != once.checked_laminates
                || elsewhere.angles != once.angles,
            "ein anderer Startwert muss einen anderen Lauf ergeben"
        );
    }

    /// It reports which generation it last improved in, which is what says
    /// whether the run was long enough.
    #[test]
    fn it_says_when_it_stopped_improving() {
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        let bred =
            genetic(&input, &carbon(), &default_criterion_registry(), &quick(), 200_000).unwrap();
        let at = bred.last_improvement.expect("die genetische Suche zaehlt Generationen");
        assert!(at <= quick().max_generations);

        // And the other three have no generations to report.
        assert_eq!(run(&input).unwrap().last_improvement, None);
    }

    /// Every operator runs and none of them produces a genome the rest cannot
    /// use: the sizes stay consistent, the angles stay in the allowed set, and
    /// the ply count stays within the bounds.
    #[test]
    fn the_operators_leave_a_usable_population() {
        let input = OptimizationInput {
            angles: vec![0.0, 30.0, -30.0, 60.0, -60.0, 90.0],
            ..base(vec![load_case(loads(300.0, 0.0, 100.0))])
        };
        let bred = genetic(
            &input,
            &carbon(),
            &default_criterion_registry(),
            &GeneticParameters { max_generations: 15, ..Default::default() },
            200_000,
        )
        .unwrap();

        assert!(bred.succeeded);
        assert_eq!(bred.angles.len(), bred.layer_count, "unsymmetrisch: kein Spiegeln");
        for angle in &bred.angles {
            assert!(input.angles.contains(angle), "{angle} stammt nicht aus der Auswahl");
        }
    }

    /// A budget stops it, and an empty population is refused rather than
    /// indexed into.
    #[test]
    fn the_genetic_guards_hold() {
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        let materials = carbon();
        let criteria = default_criterion_registry();

        assert!(matches!(
            genetic(&input, &materials, &criteria, &quick(), 20),
            Err(OptimizationError::BudgetSpent { .. })
        ));
        assert_eq!(
            genetic(
                &input,
                &materials,
                &criteria,
                &GeneticParameters { parents: 0, ..quick() },
                200_000
            ),
            Err(OptimizationError::EmptyPopulation)
        );
    }

    #[test]
    fn the_guards_refuse_what_cannot_be_searched() {
        let materials = carbon();
        let criteria = default_criterion_registry();
        let ok = base(vec![load_case(loads(100.0, 0.0, 0.0))]);

        assert_eq!(
            sequential_decision(
                &OptimizationInput { angles: vec![], ..ok.clone() },
                &materials,
                &criteria
            ),
            Err(OptimizationError::NoAngles)
        );
        assert_eq!(
            sequential_decision(
                &OptimizationInput { constraints: vec![], ..ok.clone() },
                &materials,
                &criteria
            ),
            Err(OptimizationError::NoConstraints)
        );
        assert_eq!(
            sequential_decision(
                &OptimizationInput { thickness: 0.0, ..ok.clone() },
                &materials,
                &criteria
            ),
            Err(OptimizationError::NonPositiveThickness)
        );
        assert_eq!(
            sequential_decision(
                &OptimizationInput { material_id: "nope".to_string(), ..ok.clone() },
                &materials,
                &criteria
            ),
            Err(OptimizationError::UnknownMaterial { id: "nope".to_string() })
        );

        // And a load no stack of these angles can ever carry stops rather than
        // running forever, which is what the original does.
        assert_eq!(
            sequential_decision(
                &OptimizationInput {
                    max_layers: 12,
                    constraints: vec![load_case(loads(1.0e7, 0.0, 0.0))],
                    ..ok
                },
                &materials,
                &criteria
            ),
            Err(OptimizationError::Exhausted { layers: 12 })
        );
    }

    /// Reserve factors that decide nothing are not calculated exactly. Seeds,
    /// plates and constraints of all kinds: the answer is the same to the last
    /// bit as with every one calculated.
    #[test]
    fn saving_calculations_does_not_change_the_genetic_search() {
        let (materials, criteria) = (carbon(), default_criterion_registry());
        let buckling = |bc, d_matrix, terms, ansatz| Constraint::Buckling {
            input: BucklingInput { ansatz, ..plate([-20.0, -5.0, 8.0], bc, d_matrix, terms) },
        };
        use crate::plate::Ansatz::{Beam, Legendre};
        use BoundaryCondition::{ClampedClamped, ClampedFree, SimplySimply};
        let cases = [
            vec![buckling(SimplySimply, DMatrixKind::Standard, 12, Legendre)],
            vec![buckling(ClampedFree, DMatrixKind::Standard, 6, Legendre)],
            vec![buckling(ClampedClamped, DMatrixKind::ALL[1], 6, Beam)],
            vec![load_case(loads(900.0, 200.0, 0.0)), buckling(SimplySimply, DMatrixKind::ALL[2], 6, Legendre)],
            vec![load_case(loads(900.0, 200.0, 100.0)), load_case(loads(-300.0, 0.0, 200.0))],
        ];
        let (mut few, mut all) = (0, 0);
        for (case, constraints) in cases.into_iter().enumerate() {
            let input = OptimizationInput { n_candidates: Some(5), max_layers: 40, ..base(constraints) };
            for seed in 1..=2 {
                let parameters =
                    GeneticParameters { parents: 10, children: 12, max_generations: 8, delta_max_layers: 1, seed, ..Default::default() };
                let run = |thorough| {
                    let monitor: &mut Monitor = &mut |_| true;
                    let mut search = Evaluator::new(&input, &materials, &criteria, false, 100_000, monitor).unwrap();
                    search.thorough = thorough;
                    genetic::run(&mut search, &parameters).unwrap()
                };
                let (quick, thorough) = (run(false), run(true));
                few += quick.constraint_evaluations;
                all += thorough.constraint_evaluations;
                assert_eq!(
                    OptimizationResult { constraint_evaluations: thorough.constraint_evaluations, ..quick },
                    thorough,
                    "case {case}, seed {seed}"
                );
            }
        }
        assert!(few < all, "{few} of {all}");
    }

    /// Extra criteria make every candidate's reserve factor the minimum over
    /// the list, so the thinnest stack that carries the load under the list
    /// can be no thinner than under any one of its criteria - checked against
    /// the single-criterion searches - and its reported reserve factor is the
    /// smallest of the single-criterion ones on that same stack.
    #[test]
    fn extra_criteria_can_only_thicken_the_exhaustive_answer() {
        let constraints = vec![load_case(loads(300.0, -120.0, 60.0))];
        let search = |criterion: &str, extras: &[&str]| {
            let input = OptimizationInput {
                criterion_id: criterion.to_string(),
                extra_criteria: extras.iter().map(|e| e.to_string()).collect(),
                ..base(constraints.clone())
            };
            exhaustive(&input, &carbon(), &default_criterion_registry(), 200_000).unwrap()
        };
        let listed = search("max_stress", &["hashin"]);
        let max_stress = search("max_stress", &[]);
        let hashin = search("hashin", &[]);
        assert!(listed.succeeded && max_stress.succeeded && hashin.succeeded);
        assert!(listed.layer_count >= max_stress.layer_count.max(hashin.layer_count));

        let on_listed_stack = |criterion: &str| {
            let input = OptimizationInput { criterion_id: criterion.to_string(), ..base(constraints.clone()) };
            let clt = build(&listed.angles, &input, &carbon(), listed.symmetric).unwrap();
            constraints[0].reserve_factor(&clt, &carbon(), &default_criterion_registry()).unwrap()
        };
        let expected = on_listed_stack("max_stress").min(on_listed_stack("hashin"));
        assert_eq!(listed.min_reserve_factor.to_bits(), expected.to_bits());
    }

    /// F4.4: asking for more candidates changes what is reported, never what
    /// is found - with one (or none said) every search answers exactly as
    /// before, and with ten the first candidate is that same answer, the
    /// rest ranked behind it, feasible, and each sequence once.
    #[test]
    fn candidates_do_not_change_the_search() {
        let materials = carbon();
        let criteria = default_criterion_registry();
        let input = OptimizationInput {
            angles: vec![0.0, 45.0, -45.0, 90.0],
            constraints: vec![load_case(loads(300.0, 150.0, 60.0))],
            max_layers: 40,
            ..base(vec![])
        };
        let with = |n: Option<usize>| OptimizationInput { n_candidates: n, ..input.clone() };
        let genetic_params = GeneticParameters { max_generations: 25, ..GeneticParameters::default() };
        type Search<'a> = Box<dyn Fn(&OptimizationInput) -> OptimizationResult + 'a>;
        let searches: Vec<(&str, Search)> = vec![
            ("sequential", Box::new(|i| sequential_decision(i, &materials, &criteria).unwrap())),
            ("exhaustive", Box::new(|i| exhaustive(i, &materials, &criteria, 200_000).unwrap())),
            (
                "todoroki",
                Box::new(|i| todoroki(&OptimizationInput { symmetric: true, ..i.clone() }, &materials, &criteria, 200_000).unwrap()),
            ),
            ("genetic", Box::new(|i| genetic(i, &materials, &criteria, &genetic_params, 1_000_000).unwrap())),
        ];
        for (name, search) in &searches {
            let before = search(&with(None));
            let one = search(&with(Some(1)));
            assert_eq!(one, before, "{name}: n_candidates = 1 must be today's answer");
            assert_eq!(before.candidates.len(), 1, "{name}");
            assert_eq!(before.candidates[0].angles, before.angles, "{name}");

            let ten = search(&with(Some(10)));
            assert_eq!(ten.angles, before.angles, "{name}: same best");
            if *name != "exhaustive" {
                assert_eq!(ten.checked_laminates, before.checked_laminates, "{name}: no more work");
            }
            assert_eq!(ten.candidates[0], before.candidates[0], "{name}");
            assert!(ten.candidates.len() <= 10, "{name}");
            for (i, c) in ten.candidates.iter().enumerate() {
                assert!(c.min_reserve_factor >= 1.0, "{name}: candidate {i} does not carry the load");
                assert!(ten.candidates[..i].iter().all(|d| d.angles != c.angles), "{name}: duplicate {:?}", c.angles);
                // Each candidate's figure is the stack's own.
                let check = worst_case(&c.angles, &input, &materials, c.symmetric);
                assert_eq!(check, c.min_reserve_factor, "{name}: candidate {i}");
            }
            if *name == "exhaustive" || *name == "todoroki" {
                assert!(ten.candidates.len() > 1, "{name} has runners-up in hand");
                assert!(
                    ten.candidates.windows(2).all(|w| w[0].min_reserve_factor >= w[1].min_reserve_factor),
                    "{name}: best first"
                );
            }
        }
    }

    fn plate(load: [f64; 3], bc: BoundaryCondition, d_matrix: DMatrixKind, terms: usize) -> BucklingInput {
        BucklingInput {
            width: 300.0,
            n_x: load[0],
            n_y: load[1],
            n_xy: load[2],
            bc_x: bc,
            m: terms,
            n: terms,
            d_matrix,
            ..Default::default()
        }
    }

    /// No stack of a branch buckles later than its bound says.
    #[test]
    fn no_stack_is_better_than_its_bound() {
        let materials = carbon();
        let mut finite = 0;
        let choices = [0.0, 45.0, -45.0, 90.0, 30.0, -60.0];
        let mut state = 1u64;
        let mut random = |n: usize| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as usize % n
        };
        let stiffest = crate::plate::bound::stiffest_material(&materials["cfk"], &choices).unwrap();
        let mut catalogue = materials.clone();
        catalogue.insert("stiffest".into(), stiffest);
        for run in 0..300 {
            let load = [[-1.0, 0.0, 0.0], [-1.0, -0.5, 0.3], [0.0, 0.0, 1.0], [1.0, -1.0, 0.0]][random(4)];
            let bc = [
                BoundaryCondition::SimplySimply,
                BoundaryCondition::ClampedClamped,
                BoundaryCondition::ClampedFree,
                BoundaryCondition::SimplyClamped,
            ][random(4)];
            let input = plate(load, bc, DMatrixKind::ALL[random(3)], 4 + random(4));
            if !crate::plate::bound::applies(&input) {
                continue;
            }
            let path: Vec<f64> = (0..2 + random(5)).map(|_| choices[random(6)]).collect();
            let fixed = 1 + random(path.len() - 1);
            let factor = |known: usize| {
                let mut laminate = Laminate::new("", "");
                laminate.symmetric = random_symmetry(run);
                for (i, angle) in path.iter().enumerate() {
                    let id = if i < known { "cfk" } else { "stiffest" };
                    laminate.layers.push(Layer::new("", "", id, *angle, 0.25));
                }
                let clt = CltLaminate::new(&laminate, &catalogue).unwrap();
                crate::plate::BucklingProblem::new(&input).unwrap().critical_factor(&clt).unwrap()
            };
            if let (Some(bound), Some(exact)) = (factor(fixed), factor(path.len())) {
                finite += 1;
                assert!(exact <= bound * (1.0 + 1e-7), "{run}: {exact} > {bound}");
            }
        }
        assert!(finite > 150, "{finite}");
    }

    fn random_symmetry(run: usize) -> bool {
        run.is_multiple_of(2)
    }

    /// Leaving out branches saves work and changes nothing.
    #[test]
    fn pruning_finds_what_enumeration_finds() {
        let materials = carbon();
        let mut input = base(vec![Constraint::Buckling {
            input: plate([-40.0, -10.0, 0.0], BoundaryCondition::SimplySimply, DMatrixKind::Standard, 6),
        }]);
        input.thickness = 0.25;
        let found = exhaustive(&input, &materials, &default_criterion_registry(), 100_000).unwrap();
        let layers = found.angles.len();
        let count = input.angles.len().pow(layers as u32);
        let mut best = (Vec::new(), 0.0);
        for mut number in 0..count {
            let mut angles = Vec::new();
            for _ in 0..layers {
                angles.insert(0, input.angles[number % input.angles.len()]);
                number /= input.angles.len();
            }
            let factor = worst_case(&angles, &input, &materials, true);
            if factor > best.1 {
                best = (angles, factor);
            }
        }
        assert_eq!(found.min_reserve_factor, best.1);
        assert_eq!(found.angles, best.0);
        assert!(layers >= 3 && found.checked_laminates < count / 2, "{layers} plies, {} of {count}", found.checked_laminates);
        // With runners-up the best stays the same.
        input.n_candidates = Some(5);
        let five = exhaustive(&input, &materials, &default_criterion_registry(), 100_000).unwrap();
        assert_eq!(five.candidates[0], found.candidates[0]);
        assert_eq!(five.candidates.len(), 5);
    }

    /// With a prescribed strain the reserve factor does not depend on the
    /// number of plies. eLamX 3.0 never came back from this.
    #[test]
    fn a_reserve_just_below_the_limit_is_not_written_as_the_limit() {
        let said = |reserve_factor| OptimizationError::NotReachable { reserve_factor, layers: 8 }.to_string();
        assert!(said(0.99996).contains("is 0.99996, and"), "{}", said(0.99996));
        assert!(said(0.41234).contains("is 0.412, and"), "{}", said(0.41234));
    }

    #[test]
    fn a_requirement_no_ply_count_can_meet_ends_the_search() {
        let mut input = base(vec![Constraint::Clt {
            loads: Loads::default(),
            strains: Strains { epsilon_x: 0.1, ..Default::default() },
            use_strain: [true, false, false, false, false, false],
            keep_hygrothermal_constant: false,
            transverse: TransverseForces::default(),
        }]);
        input.max_layers = 2000;
        for method in [Method::Sequential, Method::BranchAndBound, Method::Todoroki, Method::Genetic(&quick())] {
            let outcome =
                optimize(method, &input, &carbon(), &default_criterion_registry(), usize::MAX, &mut |_| true);
            assert!(matches!(outcome, Err(OptimizationError::NotReachable { .. })), "{method:?}: {outcome:?}");
        }
    }

    #[test]
    fn the_caller_sees_the_best_stack_so_far_and_can_stop() {
        let input = base(vec![load_case(loads(1200.0, 0.0, 0.0))]);
        let mut seen = Vec::new();
        let outcome = optimize(
            Method::BranchAndBound,
            &input,
            &carbon(),
            &default_criterion_registry(),
            usize::MAX,
            &mut |progress| {
                seen.push(progress());
                seen.len() < 60
            },
        );
        assert_eq!(outcome, Err(OptimizationError::Cancelled));
        assert_eq!(seen.len(), 60);
        // The sequential search has long delivered a stack that works.
        let best = seen[59].best.clone().expect("a stack to show");
        assert!(best.min_reserve_factor >= 1.0);
        assert_eq!(best.layer_count, run(&input).unwrap().layer_count);
        assert!(seen.windows(2).all(|w| w[0].checked_laminates <= w[1].checked_laminates));
    }

    #[test]
    fn a_population_that_does_not_fit_into_memory_is_refused() {
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        for params in [
            GeneticParameters { parents: 1_000_000_000, ..quick() },
            GeneticParameters { children: usize::MAX, ..quick() },
        ] {
            let outcome = genetic(&input, &carbon(), &default_criterion_registry(), &params, usize::MAX);
            assert!(matches!(outcome, Err(OptimizationError::TooLarge { .. })), "{outcome:?}");
        }
    }

    #[test]
    fn the_genetic_search_stops_when_nothing_improves() {
        let params = GeneticParameters { stop_after_unchanged: 20, max_generations: 100_000, ..quick() };
        let input = base(vec![load_case(loads(400.0, 0.0, 0.0))]);
        let result = genetic(&input, &carbon(), &default_criterion_registry(), &params, usize::MAX).unwrap();
        assert!(result.succeeded);
    }

    /// A cured laminate: the reserve factor on the load alone differs from that
    /// on load and cooling together, and the search uses the one asked for.
    #[test]
    fn the_temperature_change_can_be_held_constant() {
        let mut materials = carbon();
        materials.get_mut("cfk").unwrap().alpha_t_nor = 3.0e-5;
        let mut cold = loads(300.0, 0.0, 100.0);
        cold.delta_t = -100.0;
        let factor = |keep| {
            let mut constraint = load_case(cold);
            let Constraint::Clt { keep_hygrothermal_constant, .. } = &mut constraint else { unreachable!() };
            *keep_hygrothermal_constant = keep;
            worst_case(&[0.0, 90.0, 45.0], &base(vec![constraint]), &materials, true)
        };
        assert!((factor(true) - factor(false)).abs() > 0.01, "{} {}", factor(true), factor(false));
    }

    /// The reserve factor of a found stack is the one of the strength page.
    #[test]
    fn transverse_forces_count() {
        let mut materials = carbon();
        let cfk = materials.get_mut("cfk").unwrap();
        cfk.additional_values.insert(R13.to_string(), 80.0);
        cfk.additional_values.insert(R23.to_string(), 50.0);
        // Few plies: the exact search grows with the angles to the power of them.
        let forces = TransverseForces { q_x: 25.0, q_y: 0.0 };
        let mut constraint = load_case(Loads { n_x: 10.0, ..Default::default() });
        let Constraint::Clt { transverse, .. } = &mut constraint else { unreachable!() };
        *transverse = forces;
        let input = base(vec![constraint]);
        let criteria = default_criterion_registry();
        for method in [Method::Sequential, Method::BranchAndBound, Method::Todoroki, Method::Genetic(&quick())] {
            let found = optimize(method, &input, &materials, &criteria, usize::MAX, &mut |_| true).unwrap();
            let clt = build(&found.angles, &input, &materials, found.symmetric).unwrap();
            let shear = crate::detail::interlaminar::calculate(&clt, &materials, &forces).unwrap();
            let shear = shear.plies[shear.critical.unwrap()].reserve_factor.unwrap();
            assert!(shear >= 1.0 - 1.0e-9 && (found.min_reserve_factor / shear - 1.0).abs() < 1.0e-9, "{method:?}: {found:?} {shear}");
        }
        let without = optimize(Method::Sequential, &input, &carbon(), &criteria, usize::MAX, &mut |_| true);
        assert!(matches!(without, Err(OptimizationError::BadConstraint { .. })), "{without:?}");
    }

    /// Once before the search, not as a search in which every stack fails.
    #[test]
    fn a_plate_that_cannot_be_calculated_is_named() {
        let mut free = plate([-1.0, 0.0, 0.0], BoundaryCondition::FreeFree, DMatrixKind::Standard, 6);
        free.bc_y = BoundaryCondition::FreeFree;
        let input = base(vec![Constraint::Buckling { input: free }]);
        assert!(matches!(run(&input), Err(OptimizationError::BadConstraint { .. })));
    }
}
