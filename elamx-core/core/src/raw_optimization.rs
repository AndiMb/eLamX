//! Raw data of a search for a stacking sequence: how the best stack developed
//! and what the search ended with. See [`crate::raw`] for the shape.

use crate::failure::CriterionRegistry;
use crate::model::Material;
use crate::optimization::{optimize, Candidate, Method, OptimizationError, OptimizationInput, OptimizationResult};
use crate::raw::{Axis, Quantity, Text};
use crate::raw_clt::Raw;
use std::collections::HashMap;

/// Runs the search again and records each time the best stack changed.
pub fn optimization(
    method: Method,
    input: &OptimizationInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
    budget: usize,
) -> Result<(OptimizationResult, Vec<Quantity>, Vec<Text>), OptimizationError> {
    let mut course: Vec<[f64; 4]> = Vec::new();
    let mut last: Option<Candidate> = None;
    let result = optimize(method, input, materials, criteria, budget, &mut |progress| {
        let now = progress();
        if now.best != last {
            if let Some(best) = &now.best {
                course.push([
                    now.checked_laminates as f64,
                    now.constraint_evaluations as f64,
                    best.layer_count as f64,
                    best.min_reserve_factor,
                ]);
            }
            last = now.best;
        }
        true
    })?;
    let mut raw = Raw::new("optimization");
    raw.add(
        "course", "", "Verlauf: jede Verbesserung des besten Aufbaus", "Course: every improvement of the best stack", "",
        vec![
            Axis::numbered("Verbesserung", "Improvement", course.len()),
            Axis::new("Größe", "Quantity", ["Aufbauten / stacks", "Rechnungen / evaluations", "Lagen / plies", "RF"]),
        ],
        course.concat(),
    );
    let plies = result.candidates.iter().map(|c| c.angles.len()).max().unwrap_or(0);
    raw.add(
        "candidate_angles", "α", "Winkel der besten Aufbauten (NaN: weniger Lagen; symmetrische nur zur Hälfte)",
        "Angles of the best stacks (NaN: fewer plies; symmetric ones only half)", "°",
        vec![Axis::numbered("Rang", "Rank", result.candidates.len()), Axis::numbered("Lage", "Ply", plies)],
        result.candidates.iter().flat_map(|c| (0..plies).map(|i| c.angles.get(i).copied().unwrap_or(f64::NAN))).collect(),
    );
    raw.add(
        "candidate_reserve_factors", "RF", "Reservefaktoren der besten Aufbauten", "Reserve factors of the best stacks", "",
        vec![Axis::numbered("Rang", "Rank", result.candidates.len())],
        result.candidates.iter().map(|c| c.min_reserve_factor).collect(),
    );
    let notes = vec![Text::new(
        &format!("{} Aufbauten geprüft, {} Einzelrechnungen.", result.checked_laminates, result.constraint_evaluations),
        &format!("{} stacks checked, {} single calculations.", result.checked_laminates, result.constraint_evaluations),
    )];
    Ok((result, raw.quantities, notes))
}
