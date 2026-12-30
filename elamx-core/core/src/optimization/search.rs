//! The three searches that always answer the same question the same way:
//! sequential decision, branch and bound, and Todoroki's.

use super::evaluate::{Evaluator, Ply};
use super::{Candidate, OptimizationError, OptimizationResult};

/// Ends a search that adds ply after ply when it cannot reach its goal: with a
/// prescribed strain, for example, the reserve factor does not depend on the
/// number of plies. If it rises no faster than before and would stay below 1 at
/// the same rate up to a thousand plies, the search is hopeless.
///
/// Reference: Optimizer.java, LayerLimit
pub(super) struct LayerLimit {
    best: f64,
    last: (f64, usize),
    last_slope: f64,
    steps: usize,
}

impl LayerLimit {
    const MAX_LAYERS: usize = 1000;
    /// Steps between two comparisons.
    const INTERVAL: usize = 50;

    pub fn new() -> Self {
        LayerLimit { best: f64::NEG_INFINITY, last: (0.0, 0), last_slope: f64::NEG_INFINITY, steps: 0 }
    }

    /// To be called after every step that has not reached the goal, with the
    /// plies of the whole stack and its reserve factor.
    pub fn check(&mut self, layers: usize, reserve_factor: f64) -> Result<(), OptimizationError> {
        self.best = self.best.max(reserve_factor);
        let mut hopeless = layers >= Self::MAX_LAYERS;
        if self.steps.is_multiple_of(Self::INTERVAL) {
            if self.steps > 0 {
                let slope = (self.best - self.last.0) / (layers as f64 - self.last.1 as f64);
                let reachable = self.best + slope * (Self::MAX_LAYERS as f64 - layers as f64);
                hopeless |= slope <= self.last_slope && reachable < 1.0;
                self.last_slope = slope;
            }
            self.last = (self.best, layers);
        }
        self.steps += 1;
        if hopeless {
            return Err(OptimizationError::NotReachable { reserve_factor: self.best, layers });
        }
        Ok(())
    }
}

/// See [`super::sequential_decision`]. Returns the stored angles and their
/// reserve factor.
pub(super) fn sequential(search: &mut Evaluator) -> Result<(Vec<f64>, f64), OptimizationError> {
    let choices = &search.input.angles;
    let max_layers = search.input.max_layers;
    let mut angles: Vec<f64> = Vec::new();
    let mut limit = LayerLimit::new();
    while angles.len() < max_layers {
        // Where the new ply goes is `getNumberofLayers() / 2` in the Java, and
        // that count is the WHOLE stack - doubled for a symmetric one. So the
        // index works out differently in the two cases, and both are right:
        // a symmetric stack appends to its stored half, which puts the ply at
        // the mid-plane and leaves the outer ones outer; an unsymmetric one
        // inserts in the middle of the real sequence.
        let at = if search.symmetric { angles.len() } else { angles.len() / 2 };
        angles.insert(at, choices[0]);
        let mut best = (choices[0], f64::NEG_INFINITY);
        for choice in choices {
            angles[at] = *choice;
            let factor = search.reserve_factor_of(&angles, f64::NEG_INFINITY)?;
            if factor > best.1 {
                best = (*choice, factor);
            }
        }
        angles[at] = best.0;
        search.checked += 1;
        search.offer(&angles, best.1);
        if best.1 >= 1.0 {
            return Ok((angles, best.1));
        }
        limit.check(search.layer_count(angles.len()), best.1)?;
    }
    Err(OptimizationError::Exhausted { layers: max_layers })
}

/// The fewest super layers that carry the load, as stored plies.
pub(super) fn super_layers(search: &mut Evaluator) -> Result<usize, OptimizationError> {
    let mut limit = LayerLimit::new();
    for count in 1..=search.input.max_layers {
        let factor = search.reserve_factor(&vec![Ply::Super; count], f64::NEG_INFINITY)?;
        search.checked += 1;
        if factor >= 1.0 {
            return Ok(count);
        }
        limit.check(search.layer_count(count), factor)?;
    }
    Err(OptimizationError::Exhausted { layers: search.input.max_layers })
}

/// The best stacks of one ply count, at most `size`. The first of equals stays
/// first.
struct Pool {
    size: usize,
    stacks: Vec<(Vec<f64>, f64)>,
}

impl Pool {
    fn new(size: usize) -> Self {
        Pool { size, stacks: Vec::new() }
    }

    fn add(&mut self, angles: &[f64], factor: f64) {
        let at = self.stacks.partition_point(|(_, f)| *f >= factor);
        if at < self.size {
            self.stacks.insert(at, (angles.to_vec(), factor));
            self.stacks.truncate(self.size);
        }
    }

    /// A stack must be better than this to matter.
    fn threshold(&self) -> f64 {
        if self.stacks.len() < self.size {
            f64::NEG_INFINITY
        } else {
            self.stacks[self.size - 1].1
        }
    }
}

/// See [`super::exhaustive`].
pub(super) fn branch_and_bound(search: &mut Evaluator) -> Result<OptimizationResult, OptimizationError> {
    // The sequential search quickly finds a ply count that works. If it finds
    // that none does, this one would never end either.
    let sequential = match sequential(search) {
        Ok(found) => Some(found),
        Err(OptimizationError::Exhausted { .. }) => None,
        Err(e) => return Err(e),
    };
    let size = search.input.candidate_count();
    for layers in 1..=search.input.max_layers {
        let mut pool = Pool::new(size);
        // Below 1 a stack is not acceptable. At the ply count of the sequential
        // search its stack is known already - of use only if no others are
        // wanted beside the best.
        let required = match &sequential {
            Some((angles, factor)) if size == 1 && angles.len() == layers => *factor,
            _ => 1.0,
        };
        let mut path = vec![0.0; layers];
        descend(search, &mut path, 0, required, &mut pool)?;
        if pool.stacks.first().is_some_and(|(_, factor)| *factor >= 1.0) {
            let candidates = pool
                .stacks
                .iter()
                .filter(|(_, factor)| *factor >= 1.0)
                .map(|(angles, factor)| search.candidate(angles, *factor))
                .collect();
            return Ok(result(search, candidates));
        }
    }
    Err(OptimizationError::Exhausted { layers: search.input.max_layers })
}

/// Depth first over all stacks of one ply count. Only the current path is kept;
/// all stacks of a level would take memory as angles^plies. Branches that
/// cannot hold a better stack are left out.
fn descend(
    search: &mut Evaluator,
    path: &mut [f64],
    position: usize,
    required: f64,
    pool: &mut Pool,
) -> Result<(), OptimizationError> {
    if position == path.len() {
        let factor = search.reserve_factor_of(path, pool.threshold())?;
        search.checked += 1;
        if factor > pool.threshold() {
            pool.add(path, factor);
            search.offer(path, factor);
        }
        return Ok(());
    }
    if position > 0 && !search.can_reach(&path[..position], path.len() - position, required.max(pool.threshold()))? {
        return Ok(());
    }
    for choice in 0..search.input.angles.len() {
        path[position] = search.input.angles[choice];
        descend(search, path, position + 1, required, pool)?;
    }
    Ok(())
}

/// Todoroki's search keeps every partial stack that passes, some 100 bytes each.
const MAX_SURVIVORS: usize = 1_000_000;

/// See [`super::todoroki`].
pub(super) fn todoroki(search: &mut Evaluator) -> Result<OptimizationResult, OptimizationError> {
    // As in eLamX the sequential search comes first. Its answer is one to show
    // meanwhile, and it notices a requirement no stack can meet.
    match sequential(search) {
        Ok(_) | Err(OptimizationError::Exhausted { .. }) => {}
        Err(e) => return Err(e),
    }
    let mut count = super_layers(search)?;
    let choices = &search.input.angles;
    let mut limit = LayerLimit::new();
    // Replace the super layers, outermost first, keeping what still passes.
    let mut survivors: Vec<(Vec<f64>, f64)> = vec![(Vec::new(), 0.0)];
    loop {
        let mut next: Vec<(Vec<f64>, f64)> = Vec::new();
        let mut best = 0.0f64;
        for (survivor, _) in &survivors {
            for choice in choices {
                let mut angles = survivor.clone();
                angles.push(*choice);
                let mut plies: Vec<Ply> = angles.iter().map(|a| Ply::Angle(*a)).collect();
                plies.resize(count, Ply::Super);
                let factor = search.reserve_factor(&plies, f64::NEG_INFINITY)?;
                search.checked += 1;
                best = best.max(factor);
                if factor >= 1.0 {
                    if angles.len() == count {
                        search.offer(&angles, factor);
                    }
                    if next.len() == MAX_SURVIVORS {
                        return Err(OptimizationError::TooLarge {
                            what: "partly filled stacks that carry the load",
                            maximum: MAX_SURVIVORS,
                        });
                    }
                    next.push((angles, factor));
                }
            }
        }
        if next.is_empty() {
            // The bound was too optimistic: one more super layer, start over.
            limit.check(search.layer_count(count), best)?;
            count += 1;
            if count > search.input.max_layers {
                return Err(OptimizationError::Exhausted { layers: search.input.max_layers });
            }
            survivors = vec![(Vec::new(), 0.0)];
            continue;
        }
        survivors = next;
        if survivors[0].0.len() == count {
            break;
        }
    }
    let mut pool = Pool::new(search.input.candidate_count());
    for (angles, factor) in &survivors {
        pool.add(angles, *factor);
    }
    let candidates = pool.stacks.iter().map(|(angles, factor)| search.candidate(angles, *factor)).collect();
    Ok(result(search, candidates))
}

/// The result with the first candidate as its answer.
pub(super) fn result(search: &Evaluator, candidates: Vec<Candidate>) -> OptimizationResult {
    let best = candidates[0].clone();
    OptimizationResult {
        angles: best.angles,
        symmetric: best.symmetric,
        layer_count: best.layer_count,
        min_reserve_factor: best.min_reserve_factor,
        thickness: best.thickness,
        checked_laminates: search.checked,
        constraint_evaluations: search.evaluations,
        succeeded: best.min_reserve_factor >= 1.0,
        last_improvement: None,
        candidates,
    }
}
