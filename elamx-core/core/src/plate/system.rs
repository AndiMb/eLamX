//! What a plate analysis is given and how its equations are set up and solved:
//! the choice of shape functions, the assembly of the matrices and their split
//! into independent blocks.
//!
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/
//!            Boundary/PlateBoundaries.java, RitzBlocks.java

use super::boundary::{Ansatz, Boundary, BoundaryCondition};
use super::legendre::min_terms;
use super::stiffener::{Stiffener, StiffenerDirection};
use crate::mathtools::{
    no_eigenvalue_up_to, smallest_positive_mode, solve_positive_definite, symmetric_eigen, EigenError, EigenSolution, SquareMatrix, Vectors,
};

/// The part of an input every plate analysis has.
#[derive(Debug, Clone, Copy)]
pub struct PlateGeometry<'a> {
    pub length: f64,
    pub width: f64,
    pub bc_x: BoundaryCondition,
    pub bc_y: BoundaryCondition,
    pub ansatz: Ansatz,
    pub stiffeners: &'a [Stiffener],
    /// Point loads, from the plate's centre. The polynomials get a section
    /// limit there, because the shear force jumps.
    pub point_loads: &'a [[f64; 2]],
}

/// Why a plate cannot be calculated, before anything about its load is asked.
#[derive(Debug, Clone, PartialEq)]
pub enum PlateError {
    /// m or n outside what the shape functions offer.
    TermCountOutOfRange { m: usize, n: usize, max_m: usize, max_n: usize },
    /// Plate dimensions must be strictly positive and finite.
    NonPositiveDimensions { length: f64, width: f64 },
    /// The plate can move as a whole without deforming.
    Movable,
    /// A stiffener whose stiffness, position or mass is not a usable number.
    BadStiffener { name: String },
}

impl std::fmt::Display for PlateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlateError::TermCountOutOfRange { m, n, max_m, max_n } => {
                write!(f, "Ritz term counts m={m}, n={n} must be within 1..={max_m} and 1..={max_n}")
            }
            PlateError::NonPositiveDimensions { length, width } => {
                write!(f, "plate dimensions must be positive (got length={length}, width={width})")
            }
            PlateError::Movable => write!(
                f,
                "the plate is not supported enough: it can move as a whole without deforming"
            ),
            PlateError::BadStiffener { name } => {
                write!(f, "stiffener '{name}' has a value that is not a finite number")
            }
        }
    }
}

impl std::error::Error for PlateError {}

/// Smallest distance of two section limits, relative to the span.
const MIN_GAP: f64 = 0.01;

impl PlateGeometry<'_> {
    /// Checks everything that would otherwise end as a panic or a NaN.
    pub fn check(&self, m: usize, n: usize) -> Result<(), PlateError> {
        let (max_m, max_n) = (self.ansatz.max_terms(self.bc_x), self.ansatz.max_terms(self.bc_y));
        if !(1..=max_m).contains(&m) || !(1..=max_n).contains(&n) {
            return Err(PlateError::TermCountOutOfRange { m, n, max_m, max_n });
        }
        let usable = |v: f64| v > 0.0 && v.is_finite();
        if !usable(self.length) || !usable(self.width) {
            return Err(PlateError::NonPositiveDimensions { length: self.length, width: self.width });
        }
        for s in self.stiffeners {
            let g = &s.geometry;
            let values = [s.position, g.e() * g.i(), g.g() * g.j(), g.rho() * g.a(), g.e() * g.a()];
            if !values.iter().all(|v| v.is_finite()) {
                return Err(PlateError::BadStiffener { name: s.name.clone() });
            }
        }
        Ok(())
    }

    /// The plate can be moved as a whole without deforming: all edges free, or
    /// only one of them simply supported. Beam modes do not contain these
    /// motions exactly, so eLamX has always calculated some such plates with
    /// them; the polynomials do, and the stiffness matrix would be singular.
    pub fn is_movable(&self) -> bool {
        use BoundaryCondition::{FreeFree, SimplyFree};
        self.ansatz == Ansatz::Legendre
            && matches!((self.bc_x, self.bc_y), (FreeFree, FreeFree | SimplyFree) | (SimplyFree, FreeFree))
    }

    /// Shape functions for m x n terms, which must have passed [`Self::check`].
    ///
    /// The sections of the polynomials depend on the input alone, not on the
    /// laminate. Otherwise the bound of the optimisation, which compares two
    /// laminates with the same functions, would not hold.
    pub fn boundaries(&self, m: usize, n: usize) -> (Boundary, Boundary) {
        if self.ansatz == Ansatz::Beam {
            return (Boundary::new(self.bc_x, self.length, m), Boundary::new(self.bc_y, self.width, n));
        }
        let mut x = self.sections(StiffenerDirection::Y, self.length, self.bc_x, m);
        let mut y = self.sections(StiffenerDirection::X, self.width, self.bc_y, n);
        let edges = x.is_empty()
            && y.is_empty()
            && has_singular_corner(self.bc_x, self.bc_y)
            && enough_for_edges(self.bc_x, m, self.length / self.width)
            && enough_for_edges(self.bc_y, n, self.width / self.length);
        if edges {
            x = edge_sections(m);
            y = edge_sections(n);
        }
        (
            Boundary::legendre(self.bc_x, self.length, m, &x, edges),
            Boundary::legendre(self.bc_y, self.width, n, &y, edges),
        )
    }

    /// Limits at the stiffeners of `direction`, which run across this span, and
    /// at the point loads, as far as the terms go. Displacement and slope stay
    /// free there, so the stiffener can buckle with the plate.
    fn sections(&self, direction: StiffenerDirection, size: f64, condition: BoundaryCondition, terms: usize) -> Vec<f64> {
        let mut positions: Vec<f64> = Vec::new();
        let add = |positions: &mut Vec<f64>, position: f64| {
            if position > MIN_GAP
                && position < 1.0 - MIN_GAP
                && positions.iter().all(|p| (p - position).abs() >= MIN_GAP)
            {
                positions.push(position);
            }
        };
        for s in self.stiffeners.iter().filter(|s| s.direction == direction) {
            add(&mut positions, s.position / size + 0.5);
        }
        if terms < min_terms(condition, positions.len() + 1) {
            return Vec::new();
        }
        let axis = if direction == StiffenerDirection::Y { 0 } else { 1 };
        for load in self.point_loads {
            if terms >= min_terms(condition, positions.len() + 2) {
                add(&mut positions, load[axis] / size + 0.5);
            }
        }
        positions.sort_by(f64::total_cmp);
        positions
    }

    /// Every stiffener has its like at the mirrored position.
    fn has_symmetric_stiffeners(&self) -> bool {
        let properties: [fn(&Stiffener) -> f64; 4] = [
            |s| s.geometry.e() * s.geometry.i(),
            |s| s.geometry.g() * s.geometry.j(),
            |s| s.geometry.rho() * s.geometry.a(),
            |s| s.geometry.e() * s.geometry.a(),
        ];
        self.stiffeners.iter().all(|s| {
            properties.iter().all(|property| {
                let sum_at = |position: f64| -> f64 {
                    self.stiffeners
                        .iter()
                        .filter(|t| t.direction == s.direction && t.position == position)
                        .map(property)
                        .sum()
                };
                let here = sum_at(s.position);
                (here - sum_at(-s.position)).abs() <= 1.0e-12 * here.abs()
            })
        })
    }
}

/// In a corner of a simply supported edge and a simply supported or free one
/// the moments become infinite with D16 or D26. Polynomials converge slowly
/// there.
fn has_singular_corner(x: BoundaryCondition, y: BoundaryCondition) -> bool {
    use BoundaryCondition::*;
    let clamped = x == ClampedClamped || y == ClampedClamped;
    let free = matches!(x, ClampedFree | FreeFree) && matches!(y, ClampedFree | FreeFree);
    !clamped && !free
}

/// Narrow sections at the edges are worth it when enough functions remain for
/// the inside.
fn enough_for_edges(condition: BoundaryCondition, terms: usize, ratio: f64) -> bool {
    terms as f64 >= min_terms(condition, 3) as f64 + ratio.max(1.0)
}

fn edge_sections(terms: usize) -> Vec<f64> {
    let size = (2.5 / (terms * terms) as f64).max(0.005);
    vec![size, 1.0 - size]
}

/// A solution vector as m rows of n. An empty one stays empty.
pub(super) fn shape_rows(vector: &[f64], n: usize) -> Vec<Vec<f64>> {
    vector.chunks(n).map(<[f64]>::to_vec).collect()
}

/// The split of the equations into independent blocks.
///
/// With equal opposite edges and point-symmetric stiffeners the problem does
/// not change when (x, y) turns into (-x, -y), not even with D16, D26 and
/// shear. With even and odd shape functions only terms of the same symmetry
/// then couple, and the matrices fall apart into two blocks of half the size.
pub struct RitzBlocks {
    size: usize,
    /// Empty when there is only the whole.
    blocks: Vec<Vec<usize>>,
    movable: bool,
}

impl RitzBlocks {
    pub fn new(plate: &PlateGeometry, bx: &Boundary, by: &Boundary) -> Self {
        let (m, n) = (bx.terms(), by.terms());
        let known = (0..m).all(|i| bx.parity(i) != 0) && (0..n).all(|j| by.parity(j) != 0);
        let blocks = if m * n > 1 && known && plate.has_symmetric_stiffeners() {
            [1, -1]
                .iter()
                .map(|parity| (0..m * n).filter(|i| bx.parity(i / n) * by.parity(i % n) == *parity).collect())
                .collect()
        } else {
            Vec::new()
        };
        RitzBlocks { size: m * n, blocks, movable: plate.is_movable() }
    }

    /// Number of independent blocks.
    pub fn count(&self) -> usize {
        self.blocks.len().max(1)
    }

    /// Smallest positive eigenvalue of `(K + lambda Kg) x = 0`, with its vector.
    pub fn smallest_positive_mode(&self, kg: &SquareMatrix, k: &SquareMatrix) -> Result<Option<(f64, Vec<f64>)>, EigenError> {
        if self.blocks.is_empty() {
            return smallest_positive_mode(kg, k);
        }
        let mut smallest: Option<(f64, Vec<f64>)> = None;
        for block in &self.blocks {
            let (kg, k) = (kg.extract(block), k.extract(block));
            if let Some((value, _)) = &smallest {
                if no_eigenvalue_up_to(*value, &kg, &k)? {
                    continue;
                }
            }
            if let Some((value, vector)) = smallest_positive_mode(&kg, &k)? {
                if smallest.as_ref().is_none_or(|(s, _)| value < *s) {
                    let mut full = vec![0.0; self.size];
                    for (&at, v) in block.iter().zip(vector) {
                        full[at] = v;
                    }
                    smallest = Some((value, full));
                }
            }
        }
        Ok(smallest)
    }

    /// Whether `(K + lambda Kg) x = 0` has no positive eigenvalue up to `limit`.
    pub fn no_eigenvalue_up_to(&self, limit: f64, kg: &SquareMatrix, k: &SquareMatrix) -> Result<bool, EigenError> {
        if self.blocks.is_empty() {
            return no_eigenvalue_up_to(limit, kg, k);
        }
        for block in &self.blocks {
            if !no_eigenvalue_up_to(limit, &kg.extract(block), &k.extract(block))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// All eigenvalues by ascending magnitude, with the eigenvectors asked for.
    pub fn eigen(&self, kg: &SquareMatrix, k: &SquareMatrix, vectors: Vectors) -> Result<EigenSolution, EigenError> {
        if self.blocks.is_empty() {
            return symmetric_eigen(kg, k, vectors);
        }
        let mut all: Vec<(f64, Vec<f64>)> = Vec::with_capacity(self.size);
        for block in &self.blocks {
            let part = symmetric_eigen(&kg.extract(block), &k.extract(block), vectors)?;
            for (value, vector) in part.eigenvalues.into_iter().zip(part.eigenvectors) {
                let mut full = Vec::new();
                if !vector.is_empty() {
                    full = vec![0.0; self.size];
                    for (&at, v) in block.iter().zip(vector) {
                        full[at] = v;
                    }
                }
                all.push((value, full));
            }
        }
        // Stable, so that equal ones keep the order of the blocks.
        all.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
        let mut taken = 0;
        for (value, vector) in &mut all {
            if vectors.wants(*value, taken) {
                taken += 1;
            } else {
                *vector = Vec::new();
            }
        }
        let (eigenvalues, eigenvectors) = all.into_iter().unzip();
        Ok(EigenSolution { eigenvalues, eigenvectors })
    }

    /// Squares of the natural angular frequencies from `(K + lambda M) x = 0`
    /// with the negative mass matrix M. A movable plate is allowed with
    /// polynomials: its motions without deformation have the frequency zero.
    pub fn vibration_eigen(&self, mass: &SquareMatrix, k: &SquareMatrix, vectors: Vectors) -> Result<EigenSolution, EigenError> {
        if !self.movable {
            return self.eigen(mass, k, vectors);
        }
        // K - shift M is positive definite, with eigenvalues larger by shift.
        let shift = (0..self.size)
            .map(|i| k[(i, i)] / -mass[(i, i)])
            .filter(|v| *v > 0.0)
            .fold(f64::INFINITY, f64::min);
        let mut shifted = k.clone();
        for i in 0..self.size {
            crate::mathtools::dense::add_scaled(shifted.row_mut(i), -shift, mass.row(i));
        }
        let mut solution = self.eigen(mass, &shifted, vectors)?;
        for value in &mut solution.eigenvalues {
            *value -= shift;
            if value.abs() < 1.0e-8 * shift {
                *value = 0.0;
            }
        }
        Ok(solution)
    }

    /// Solves `K x = f`.
    pub fn solve(&self, k: &SquareMatrix, f: &[f64]) -> Result<Vec<f64>, EigenError> {
        if self.blocks.is_empty() {
            return solve_positive_definite(k, f);
        }
        let mut result = vec![0.0; f.len()];
        for block in &self.blocks {
            let part: Vec<f64> = block.iter().map(|&i| f[i]).collect();
            for (&at, value) in block.iter().zip(solve_positive_definite(&k.extract(block), &part)?) {
                result[at] = value;
            }
        }
        Ok(result)
    }
}
