//! Polynomials and a few local functions as shape functions.
//!
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/Boundary/Boundary_Legendre.java
//!
//! The second derivatives of most functions are Legendre polynomials P_k,
//! k >= 2,
//!
//! ```text
//! f = P_(k+2)/((2k+1)(2k+3)) - 2 P_k/((2k-1)(2k+3)) + P_(k-2)/((2k+1)(2k-1)),
//! ```
//!
//! so that f and f' vanish at both ends. Cubics beside them satisfy only the
//! edge conditions for displacement and slope; the ones for moments and shear
//! forces follow from the minimum of the energy. The beam modes prescribe them
//! instead, and prescribe the wrong ones as soon as the plate has D16 or D26 -
//! which is why their series converges so slowly there.
//!
//! At a stiffener the plate's moment and shear force jump, and in some corners
//! the moments become infinite. Local functions (Hermite polynomials) add what
//! polynomials cannot follow there.
//!
//! The order of all functions does not depend on their number: the space of
//! m + 1 terms contains the one of m terms. So no eigenvalue can rise with more
//! terms, and the work of a load cannot fall.

use super::boundary::{BoundaryCondition, Support};
use super::quadrature::{gauss_rule, legendre, Sampled};
use crate::mathtools::dense::add_scaled;

/// Polynomials that come before the first function at a stiffener or a force.
const NODE_START: usize = 6;
/// How far the functions at the edges reach, relative to the span.
const EDGE_SIZES: [f64; 2] = [0.02, 0.004];
const TOLERANCE: f64 = 1.0e-9;
/// Values at a point: up to P_(k+2) for the last of the polynomials.
const MAX_DEGREE: usize = super::boundary::MAX_TERMS + 4;

/// A function's part between two places of the span, with x from -1 to 1.
#[derive(Debug, Clone, Copy)]
struct Piece {
    low: f64,
    high: f64,
    /// Coefficients of a cubic in x.
    cubic: [f64; 4],
    /// Degree k of the polynomial above, 0 for none. Only over the whole span.
    degree: usize,
    factor: f64,
}

impl Piece {
    fn cubic(low: f64, high: f64, cubic: [f64; 4]) -> Piece {
        Piece { low, high, cubic, degree: 0, factor: 0.0 }
    }

    /// The part mirrored at the middle of the span.
    fn mirrored(&self) -> Piece {
        let c = self.cubic;
        Piece::cubic(1.0 - self.high, 1.0 - self.low, [c[0], -c[1], c[2], -c[3]])
    }

    fn scaled(&self, factor: f64) -> Piece {
        Piece::cubic(self.low, self.high, self.cubic.map(|c| factor * c))
    }

    /// On a jump the part to the left counts. Outside the plate the functions
    /// at the edges go on.
    fn contains(&self, s: f64) -> bool {
        (s > self.low || self.low == 0.0) && (s <= self.high || self.high == 1.0)
    }

    /// The derivative of order 0 to 2 with respect to s, from the Legendre
    /// polynomials `p` at 2s - 1.
    fn value(&self, s: f64, p: &[f64], derivative: usize) -> f64 {
        let h = 0.5 * (self.high - self.low);
        let value = if self.degree == 0 {
            let x = (s - self.low) / h - 1.0;
            let c = &self.cubic;
            match derivative {
                0 => c[0] + x * (c[1] + x * (c[2] + x * c[3])),
                1 => c[1] + x * (2.0 * c[2] + x * 3.0 * c[3]),
                _ => 2.0 * c[2] + 6.0 * c[3] * x,
            }
        } else {
            let k = self.degree;
            let f = k as f64;
            self.factor
                * match derivative {
                    0 => {
                        p[k + 2] / ((2.0 * f + 1.0) * (2.0 * f + 3.0))
                            - 2.0 * p[k] / ((2.0 * f - 1.0) * (2.0 * f + 3.0))
                            + p[k - 2] / ((2.0 * f + 1.0) * (2.0 * f - 1.0))
                    }
                    1 => (p[k + 1] - p[k - 1]) / (2.0 * f + 1.0),
                    _ => p[k],
                }
        };
        value / h.powi(derivative as i32)
    }
}

fn sum_of(pieces: &[Piece], s: f64, p: &[f64], derivative: usize) -> f64 {
    pieces.iter().filter(|piece| piece.contains(s)).map(|piece| piece.value(s, p, derivative)).sum()
}

/// A function at a stiffener, a force or an edge.
struct Local {
    /// It is its turn after this many polynomials.
    polynomials: usize,
    pieces: Vec<Piece>,
    parity: i8,
}

/// The functions of one direction, on the span 0 to 1.
#[derive(Debug, Clone)]
pub(super) struct NestedLegendre {
    /// First the polynomials, then the local functions: those couple with
    /// almost all others, and at the end they disturb the factorisation least.
    functions: Vec<Vec<Piece>>,
    /// Shape functions as sums of `functions`; empty: the function itself.
    combinations: Vec<Vec<f64>>,
    /// 1 even about the middle, -1 odd, 0 neither.
    pub parities: Vec<i8>,
}

impl NestedLegendre {
    /// `nodes`: places inside the span where the second and third derivative
    /// may jump, the most important first. Mirrored ones take their turn
    /// together. `edge_start`: the number of polynomials after which the
    /// functions at the edges come, if the plate needs any.
    pub fn new(condition: BoundaryCondition, terms: usize, nodes: &[f64], edge_start: Option<usize>) -> (Self, Sampled) {
        let ends = condition.supports();
        let mut sorted = nodes.to_vec();
        sorted.sort_by(f64::total_cmp);
        let symmetric = ends.0 == ends.1
            && sorted.iter().zip(sorted.iter().rev()).all(|(s, opposite)| (s + opposite - 1.0).abs() < TOLERANCE);
        let mut locals = Vec::new();
        add_nodes(&mut locals, nodes, &sorted, symmetric);
        if let Some(start) = edge_start {
            for (i, size) in EDGE_SIZES.into_iter().enumerate() {
                add_edges(&mut locals, ends, size, start + 2 * i);
            }
        }

        let (mut polynomials, mut used) = (0, 0);
        while polynomials + used < terms {
            if locals.get(used).is_some_and(|local| local.polynomials <= polynomials) {
                used += 1;
            } else {
                polynomials += 1;
            }
        }
        let mut functions: Vec<Vec<Piece>> = (0..polynomials).map(|number| vec![polynomial(ends, number)]).collect();
        let mut parities: Vec<i8> = (0..polynomials).map(|number| if number % 2 == 0 { 1 } else { -1 }).collect();
        for local in locals.into_iter().take(used) {
            functions.push(local.pieces);
            parities.push(local.parity);
        }
        if !symmetric {
            parities.fill(0);
        }
        let mut result = NestedLegendre { functions, combinations: vec![Vec::new(); terms], parities };
        let mut sampled = result.sample();
        result.orthogonalise(&mut sampled, polynomials);
        (result, sampled)
    }

    /// Places between which all functions are polynomials.
    fn limits(&self) -> Vec<f64> {
        let mut all: Vec<f64> = self.functions.iter().flatten().flat_map(|piece| [piece.low, piece.high]).collect();
        all.sort_by(f64::total_cmp);
        // Mirrored places differ by rounding.
        all.dedup_by(|next, kept| *next - *kept <= TOLERANCE);
        all
    }

    fn sample(&self) -> Sampled {
        let terms = self.functions.len();
        let limits = self.limits();
        let (points, rule) = gauss_rule(terms + 6);
        let count = points.len() * (limits.len() - 1);
        let mut weights = Vec::with_capacity(count);
        let mut values: Vec<[Vec<f64>; 3]> =
            (0..terms).map(|_| std::array::from_fn(|_| Vec::with_capacity(count))).collect();
        let mut p = [0.0; MAX_DEGREE + 1];
        for section in limits.windows(2) {
            let h = 0.5 * (section[1] - section[0]);
            let middle = 0.5 * (section[1] + section[0]);
            for (x, w) in points.iter().zip(&rule) {
                let s = middle + h * x;
                legendre(2.0 * s - 1.0, &mut p);
                weights.push(w * h);
                for (pieces, function) in self.functions.iter().zip(&mut values) {
                    for (d, column) in function.iter_mut().enumerate() {
                        column.push(sum_of(pieces, s, &p, d));
                    }
                }
            }
        }
        Sampled { weights, values }
    }

    /// Takes the parts of all functions before out of the local ones, so that
    /// the integrals over the products of second derivatives vanish. The space
    /// stays the same, but without functions that are almost equal, as at two
    /// stiffeners side by side. The polynomials have this property already.
    fn orthogonalise(&mut self, sampled: &mut Sampled, polynomials: usize) {
        let terms = self.functions.len();
        let product = |a: &[f64], b: &[f64]| -> f64 {
            a.iter().zip(b).zip(&sampled.weights).map(|((a, b), w)| w * a * b).sum()
        };
        let mut norms = vec![0.0; terms];
        for i in 0..terms {
            let (before, rest) = sampled.values.split_at_mut(i);
            let own = &mut rest[0];
            if i >= polynomials {
                let mut combination = vec![0.0; i + 1];
                combination[i] = 1.0;
                // Twice because of rounding.
                for _ in 0..2 {
                    for (k, other) in before.iter().enumerate() {
                        if norms[k] == 0.0 || self.parities[i] * self.parities[k] < 0 {
                            continue;
                        }
                        let factor = -product(&own[2], &other[2]) / norms[k];
                        for (values, others) in own.iter_mut().zip(other) {
                            add_scaled(values, factor, others);
                        }
                        if self.combinations[k].is_empty() {
                            combination[k] += factor;
                        } else {
                            add_scaled(&mut combination[..=k], factor, &self.combinations[k]);
                        }
                    }
                }
                let scale = 1.0 / product(&own[2], &own[2]).sqrt();
                own.iter_mut().flatten().chain(&mut combination).for_each(|v| *v *= scale);
                self.combinations[i] = combination;
            }
            norms[i] = product(&own[2], &own[2]);
        }
    }

    /// The derivative of order 0 to 2 of function `i` at `s` (0 to 1) with
    /// respect to s. Where it jumps, the value to the left.
    pub fn value(&self, i: usize, s: f64, derivative: usize) -> f64 {
        let mut p = [0.0; MAX_DEGREE + 1];
        legendre(2.0 * s - 1.0, &mut p[..self.functions.len() + 5]);
        if self.combinations[i].is_empty() {
            return sum_of(&self.functions[i], s, &p, derivative);
        }
        self.combinations[i]
            .iter()
            .zip(&self.functions)
            .filter(|(factor, _)| **factor != 0.0)
            .map(|(factor, pieces)| factor * sum_of(pieces, s, &p, derivative))
            .sum()
    }
}

/// Polynomials by rising degree; with equal ends even and odd in turn.
fn polynomial(ends: (Support, Support), number: usize) -> Piece {
    use Support::*;
    let cubics: &[[f64; 4]] = match ends {
        (Simple, Simple) => &[[1.0, 0.0, -1.0, 0.0], [0.0, 1.0, 0.0, -1.0]],
        (Clamped, Clamped) => &[],
        (Clamped, Free) => &[[1.0, 2.0, 1.0, 0.0], [2.0, 3.0, 0.0, -1.0]],
        (Free, Free) => &[
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-1.0 / 3.0, 0.0, 1.0, 0.0],
            [0.0, -0.6, 0.0, 1.0],
        ],
        (Simple, Clamped) => &[[1.0, -1.0, -1.0, 1.0]],
        _ => &[[1.0, 1.0, 0.0, 0.0], [1.0, 2.0, 1.0, 0.0], [-2.0, -3.0, 0.0, 1.0]],
    };
    match cubics.get(number) {
        Some(cubic) => Piece::cubic(0.0, 1.0, *cubic),
        None => {
            let degree = 2 + number - cubics.len();
            // The integral over the square of the second derivative is 1.
            let factor = (degree as f64 + 0.5).sqrt() * 0.5f64.powf(1.5);
            Piece { low: 0.0, high: 1.0, cubic: [0.0; 4], degree, factor }
        }
    }
}

/// Displacement 1 (`kind` 0) or slope 1 (`kind` 1) at the left end of a part
/// of half length `h`, neither at the right one.
fn falling(kind: usize, h: f64) -> [f64; 4] {
    if kind == 0 {
        [0.5, -0.75, 0.0, 0.25]
    } else {
        [0.25 * h, -0.25 * h, -0.25 * h, 0.25 * h]
    }
}

/// At each place the two Hermite functions with displacement 1 and with slope
/// 1, which reach to the places beside it. Together with the polynomials the
/// second and third derivative may then jump there in any way, so a stiffener
/// can buckle with the plate. One of them follows after each further
/// polynomial.
fn add_nodes(locals: &mut Vec<Local>, nodes: &[f64], sorted: &[f64], symmetric: bool) {
    let hermite = |node: f64, kind: usize| {
        let at = sorted.partition_point(|s| *s < node);
        let low = if at == 0 { 0.0 } else { sorted[at - 1] };
        let high = sorted.get(at + 1).copied().unwrap_or(1.0);
        let h = 0.5 * (node - low);
        let rising = if kind == 0 { [0.5, 0.75, 0.0, -0.25] } else { [-0.25 * h, -0.25 * h, 0.25 * h, 0.25 * h] };
        vec![Piece::cubic(low, node, rising), Piece::cubic(node, high, falling(kind, 0.5 * (high - node)))]
    };
    let mut done = vec![false; nodes.len()];
    for i in 0..nodes.len() {
        if done[i] {
            continue;
        }
        let opposite = (i + 1..nodes.len()).find(|&k| !done[k] && (nodes[i] + nodes[k] - 1.0).abs() < TOLERANCE);
        if let Some(k) = opposite {
            done[k] = true;
        }
        for kind in 0..2 {
            let start = NODE_START + locals.len();
            let pieces = hermite(nodes[i], kind);
            let own_parity = if kind == 0 { 1 } else { -1 };
            match opposite {
                None => locals.push(Local { polynomials: start, pieces, parity: own_parity }),
                Some(k) => {
                    let image = if symmetric {
                        pieces.iter().map(Piece::mirrored).collect()
                    } else {
                        hermite(nodes[k], kind).iter().map(|piece| piece.scaled(f64::from(own_parity))).collect::<Vec<_>>()
                    };
                    add_pair(locals, start, 1, &pieces, &image);
                }
            }
        }
    }
}

/// Hermite functions for displacement and slope at the ends, as far as those
/// are free, which reach only to the distance `size`. In corners with infinite
/// moments polynomials alone converge slowly.
fn add_edges(locals: &mut Vec<Local>, ends: (Support, Support), size: f64, start: usize) {
    for kind in ends.0.fixed().min(ends.1.fixed())..2 {
        let pieces = vec![Piece::cubic(0.0, size, falling(kind, 0.5 * size))];
        let image: Vec<Piece> = pieces.iter().map(Piece::mirrored).collect();
        if ends.0 == ends.1 {
            add_pair(locals, start, 0, &pieces, &image);
            continue;
        }
        if kind >= ends.0.fixed() {
            locals.push(Local { polynomials: start, pieces, parity: 0 });
        }
        if kind >= ends.1.fixed() {
            locals.push(Local { polynomials: start, pieces: image, parity: 0 });
        }
    }
}

/// Two functions at mirrored places as their sum and difference. A plate and
/// its mirror image get the same space that way, even where the terms suffice
/// for the sum only. `step`: polynomials between the two.
fn add_pair(locals: &mut Vec<Local>, start: usize, step: usize, pieces: &[Piece], image: &[Piece]) {
    for parity in [1i8, -1] {
        let mut both = pieces.to_vec();
        both.extend(image.iter().map(|piece| piece.scaled(f64::from(parity))));
        locals.push(Local { polynomials: if parity > 0 { start } else { start + step }, pieces: both, parity });
    }
}
