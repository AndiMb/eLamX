//! The genetic search.

use super::evaluate::Evaluator;
use super::search::{result, sequential, super_layers};
use super::{OptimizationError, OptimizationInput, OptimizationResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The knobs of the genetic search.
/// Reference: eLamX2/.../optimization/hauffe/OptimizationParameter.java
///
/// The defaults are the original's.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct GeneticParameters {
    pub parents: usize,
    pub children: usize,
    /// Chance that a gene mutates, and that the ply count does.
    pub mutation_probability: f64,
    /// Chance that an angle shifts to its neighbour in the allowed list -
    /// a gentler mutation, which is what makes a sorted angle list matter.
    pub shift_probability: f64,
    pub max_generations: usize,
    /// Generations without an improvement before the population is rebuilt
    /// around the best individual.
    pub restart_after_unchanged: usize,
    /// Generations without an improvement before the search ends, longer than
    /// two restarts.
    #[serde(default = "default_stop")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<usize>"))]
    pub stop_after_unchanged: usize,
    /// How many plies of headroom the genome carries above the best found.
    pub delta_max_layers: usize,
    /// The seed.
    ///
    /// Not in the original, which calls `Math.random()` and therefore answers
    /// a different laminate every time it is asked the same question. A search
    /// may be stochastic; a program should still be able to repeat itself.
    ///
    /// 32 bits rather than 64 because it crosses a JSON boundary, where a
    /// 64-bit integer is a `bigint` and every caller would have to care.
    pub seed: u32,
}

fn default_stop() -> usize {
    1000
}

impl Default for GeneticParameters {
    fn default() -> Self {
        GeneticParameters {
            parents: 60,
            children: 60,
            mutation_probability: 0.3,
            shift_probability: 0.2,
            max_generations: 6000,
            restart_after_unchanged: 400,
            stop_after_unchanged: default_stop(),
            delta_max_layers: 0,
            seed: 0x5eed_1a11,
        }
    }
}

/// One candidate in the population.
///
/// The genome is longer than the laminate: `angles` holds `max_layers` genes
/// and `layers` says how many of them are built. Mutating the count is
/// therefore free - the genes are already there - which is the trick that lets
/// one population search over thicknesses as well as over sequences.
#[derive(Debug, Clone, PartialEq)]
struct Individual {
    layers: usize,
    angles: Vec<f64>,
    min_reserve_factor: f64,
}

/// xorshift64*, so a run can be repeated.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // A zero state would stay zero forever.
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// In `[0, 1)`.
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// In `[0, bound)`, or zero when the bound is.
    fn below(&mut self, bound: usize) -> usize {
        if bound == 0 {
            0
        } else {
            (self.unit() * bound as f64) as usize % bound
        }
    }

    fn between(&mut self, low: usize, high: usize) -> usize {
        if high <= low {
            low
        } else {
            low + self.below(high - low)
        }
    }
}

/// Far more than helps the search; every individual is compared with every
/// child.
const MAX_POPULATION: usize = 10_000;

/// See [`super::genetic`].
///
/// Five operators make the children, in the proportions the original uses: a
/// third mutated, and a sixth each of one-point crossover, two-point
/// crossover, permutation and angle shift. Replacement is by crowding - each
/// child challenges the parent it most resembles, so the population keeps its
/// spread instead of collapsing onto one sequence.
pub(super) fn run(
    search: &mut Evaluator,
    params: &GeneticParameters,
) -> Result<OptimizationResult, OptimizationError> {
    if params.parents == 0 || params.children == 0 {
        return Err(OptimizationError::EmptyPopulation);
    }
    if params.parents > MAX_POPULATION || params.children > MAX_POPULATION {
        return Err(OptimizationError::TooLarge { what: "parents or children", maximum: MAX_POPULATION });
    }
    let input = search.input;
    let mut rng = Rng::new(params.seed as u64);

    // The upper bound, and the individual to start from.
    let (start, _) = sequential(search)?;
    // The lower bound, from super layers - the same argument todoroki makes.
    let mut min_layers = (super_layers(search)? - 1).max(1);
    let mut max_layers = start.len().saturating_add(params.delta_max_layers).min(input.max_layers.clamp(start.len(), start.len().max(1000)));
    let mut known = Known { factors: HashMap::new(), size: 2_000_000 / (max_layers + 20) };

    // The first parent is the sequential answer, its genome padded out with
    // random angles so it has room to grow, and improved ply by ply.
    let mut genome = start.clone();
    while genome.len() < max_layers {
        genome.push(input.angles[rng.below(input.angles.len())]);
    }
    let mut first = Individual { layers: start.len(), angles: genome, min_reserve_factor: 0.0 };
    known.evaluate(search, &mut first, f64::NEG_INFINITY)?;
    for layer in 0..first.layers {
        for angle in &input.angles {
            let mut other = first.clone();
            other.angles[layer] = *angle;
            known.evaluate(search, &mut other, first.min_reserve_factor)?;
            if other.min_reserve_factor > first.min_reserve_factor {
                first = other;
            }
        }
    }
    let mut parents: Vec<Individual> = vec![first];
    for _ in 1..params.parents {
        let mut fresh = random_individual(&mut rng, input, min_layers, max_layers);
        known.evaluate(search, &mut fresh, f64::NEG_INFINITY)?;
        parents.push(fresh);
    }

    let mut best = pick_best(&parents);
    search.offer(&best.angles[..best.layers], best.min_reserve_factor);
    let (mut unchanged, mut since_restart) = (0usize, 0usize);
    let mut generation_of_last_change = 0usize;

    for generation in 0..params.max_generations {
        search.generation = Some((generation, params.max_generations));
        let children = breed(&mut rng, &parents, input, params, min_layers, max_layers);
        crowding_replacement(&mut parents, children, |child, enough| known.evaluate(search, child, enough))?;
        let candidate = pick_best(&parents);
        if candidate == best {
            unchanged += 1;
            since_restart += 1;
        } else {
            best = candidate;
            search.offer(&best.angles[..best.layers], best.min_reserve_factor);
            generation_of_last_change = generation + 1;
            (unchanged, since_restart) = (0, 0);
        }

        // Rebuild around the best whenever it got thinner, or when nothing has
        // moved for long enough. The genome shrinks with it, which is what
        // narrows the search as it converges.
        if max_layers > best.layers + params.delta_max_layers || since_restart > params.restart_after_unchanged {
            since_restart = 0;
            max_layers = (best.layers + params.delta_max_layers).min(max_layers);
            min_layers = best.layers.saturating_sub(1).max(1);
            best.angles.truncate(max_layers);
            parents[0] = best.clone();
            for slot in parents.iter_mut().skip(1) {
                let mut fresh = random_individual(&mut rng, input, min_layers, max_layers);
                known.evaluate(search, &mut fresh, f64::NEG_INFINITY)?;
                *slot = fresh;
            }
        }
        if unchanged >= params.stop_after_unchanged {
            break;
        }
    }

    let mut candidates = vec![search.candidate(&best.angles[..best.layers], best.min_reserve_factor)];
    // Behind the best the rest of the population as `pick_best` would rank it:
    // carrying the load, thinner, more margin.
    let mut others: Vec<&Individual> = parents.iter().filter(|p| p.min_reserve_factor >= 1.0).collect();
    others.sort_by(|a, b| a.layers.cmp(&b.layers).then(b.min_reserve_factor.total_cmp(&a.min_reserve_factor)));
    for other in others {
        if candidates.len() >= input.candidate_count() {
            break;
        }
        let stack = &other.angles[..other.layers];
        if candidates.iter().all(|c| c.angles != stack) {
            candidates.push(search.candidate(stack, other.min_reserve_factor));
        }
    }
    let mut result = result(search, candidates);
    result.last_improvement = Some(generation_of_last_change);
    Ok(result)
}

/// Reserve factors of stacks already calculated. The search often comes back
/// to the same ones.
struct Known {
    factors: HashMap<Vec<u64>, Factor>,
    size: usize,
}

#[derive(Clone, Copy)]
enum Factor {
    Exact(f64),
    /// Calculated only as far as it took to see that it is not above this.
    AtMost(f64),
}

impl Known {
    /// Sets the reserve factor. One not above `enough` need not be exact.
    fn evaluate(&mut self, search: &mut Evaluator, individual: &mut Individual, enough: f64) -> Result<(), OptimizationError> {
        let angles = &individual.angles[..individual.layers];
        let key: Vec<u64> = angles.iter().map(|a| a.to_bits()).collect();
        individual.min_reserve_factor = match self.factors.get(&key) {
            Some(Factor::Exact(factor)) => *factor,
            Some(Factor::AtMost(factor)) if *factor <= enough => *factor,
            _ => {
                let factor = search.reserve_factor_of(angles, enough)?;
                if self.factors.len() >= self.size {
                    self.factors.clear();
                }
                self.factors.insert(key, if factor > enough { Factor::Exact(factor) } else { Factor::AtMost(enough) });
                factor
            }
        };
        search.checked += 1;
        Ok(())
    }
}

fn random_individual(
    rng: &mut Rng,
    input: &OptimizationInput,
    min_layers: usize,
    max_layers: usize,
) -> Individual {
    let layers = rng.between(min_layers, max_layers).max(1);
    let angles = (0..max_layers.max(layers))
        .map(|_| input.angles[rng.below(input.angles.len())])
        .collect();
    Individual { layers, angles, min_reserve_factor: f64::NEG_INFINITY }
}

/// The five operators, in the original's proportions: a third mutated and a
/// sixth each of the other four. At the default sixty children that is exactly
/// the original's 20/10/10/10/10.
fn breed(
    rng: &mut Rng,
    parents: &[Individual],
    input: &OptimizationInput,
    params: &GeneticParameters,
    min_layers: usize,
    max_layers: usize,
) -> Vec<Individual> {
    let n = params.children;
    let mutated = n / 3;
    let rest = (n - mutated) / 4;
    let mut children = Vec::with_capacity(n);

    let pick = |rng: &mut Rng| parents[rng.below(parents.len())].clone();

    for _ in 0..mutated {
        let mut child = pick(rng);
        if rng.unit() <= params.mutation_probability {
            child.layers = rng.between(min_layers, max_layers).max(1);
        }
        for gene in child.angles.iter_mut() {
            if rng.unit() <= params.mutation_probability {
                *gene = input.angles[rng.below(input.angles.len())];
            }
        }
        children.push(child);
    }

    // One-point and two-point crossover both produce children in pairs.
    for _ in 0..rest / 2 {
        let (mut a, mut b) = (pick(rng), pick(rng));
        let cut = rng.below(a.angles.len().min(b.angles.len()).max(1));
        swap_tail(&mut a, &mut b, cut, usize::MAX);
        children.push(a);
        children.push(b);
    }
    for _ in 0..rest / 2 {
        let (mut a, mut b) = (pick(rng), pick(rng));
        let span = a.angles.len().min(b.angles.len()).max(1);
        let first = rng.below(span);
        let second = first + rng.below(span - first);
        swap_tail(&mut a, &mut b, first, second);
        children.push(a);
        children.push(b);
    }

    // Permutation: the same genes in a new order, which keeps the mix and
    // changes only where each angle sits - the one operator that cannot make a
    // laminate out of angles it did not already have.
    for _ in 0..rest {
        let mut child = pick(rng);
        let mut pool = child.angles.clone();
        for slot in child.angles.iter_mut() {
            *slot = pool.remove(rng.below(pool.len()));
        }
        children.push(child);
    }

    // Angle shift: a gene steps to its neighbour in the allowed list rather
    // than jumping anywhere, and wraps round at the ends.
    for _ in 0..(n - children.len()) {
        let mut child = pick(rng);
        if rng.unit() <= params.mutation_probability {
            child.layers = rng.between(min_layers, max_layers).max(1);
        }
        for gene in child.angles.iter_mut() {
            if rng.unit() <= params.shift_probability {
                if let Some(at) = input.angles.iter().position(|a| a == gene) {
                    let step = if rng.unit() < 0.5 { 1 } else { input.angles.len() - 1 };
                    *gene = input.angles[(at + step) % input.angles.len()];
                }
            }
        }
        children.push(child);
    }

    children
}

fn swap_tail(a: &mut Individual, b: &mut Individual, from: usize, to: usize) {
    let end = to.min(a.angles.len()).min(b.angles.len());
    for i in from..end {
        std::mem::swap(&mut a.angles[i], &mut b.angles[i]);
    }
}

/// How unlike two individuals are: genes that differ, plus the difference in
/// ply count.
fn distance(a: &Individual, b: &Individual) -> usize {
    let shared = a.layers.min(b.layers);
    let differing = (0..shared)
        .filter(|i| a.angles.get(*i) != b.angles.get(*i))
        .count();
    differing + a.layers.abs_diff(b.layers)
}

/// Crowding: each child challenges the parent it most resembles.
///
/// Which keeps the population spread out - a child that is better than the
/// best parent but unlike it replaces its own neighbour instead, so a single
/// good sequence cannot take over.
///
/// `evaluate` sets the reserve factor of a child, exactly only above the given
/// value: up to there the child is no better than its parent, and that is all
/// that counts.
fn crowding_replacement<E>(
    parents: &mut [Individual],
    children: Vec<Individual>,
    mut evaluate: impl FnMut(&mut Individual, f64) -> Result<(), E>,
) -> Result<(), E> {
    for mut child in children {
        let Some(nearest) = (0..parents.len()).min_by_key(|i| distance(&child, &parents[*i])) else {
            continue;
        };
        let parent = &parents[nearest];
        // More margin counts while the parent does not carry the load or is as
        // thick. A thinner child must only carry it, a thicker one is of no use.
        let enough = if parent.min_reserve_factor < 1.0 || child.layers == parent.layers {
            parent.min_reserve_factor
        } else if child.layers < parent.layers {
            1.0
        } else {
            f64::INFINITY
        };
        evaluate(&mut child, enough)?;
        if child.min_reserve_factor > enough {
            parents[nearest] = child;
        }
    }
    Ok(())
}

/// The best of a population: the thinnest that carries the load, and among
/// equals the one with the most margin.
fn pick_best(parents: &[Individual]) -> Individual {
    let mut best = parents[0].clone();
    if best.min_reserve_factor < 1.0 {
        if let Some(feasible) = parents.iter().find(|p| p.min_reserve_factor >= 1.0) {
            best = feasible.clone();
        }
    }
    for candidate in parents {
        // Thinner and feasible wins; equally thick with more margin wins too.
        // The two arms do the same thing on purpose - they are two different
        // reasons, and collapsing them into one condition would hide that the
        // first requires feasibility and the second does not.
        let thinner_and_carries =
            candidate.layers < best.layers && candidate.min_reserve_factor >= 1.0;
        let same_thickness_more_margin = candidate.layers == best.layers
            && candidate.min_reserve_factor > best.min_reserve_factor;
        if thinner_and_carries || same_thickness_more_margin {
            best = candidate.clone();
        }
    }
    best
}
