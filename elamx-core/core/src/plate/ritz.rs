//! The Ritz machinery every rectangular-plate analysis shares: the matrices
//! built from integrals of the shape functions, and the evaluation of a
//! coefficient grid back into a displacement field.
//!
//! Every matrix of these analyses - stiffness, geometric stiffness, mass, of
//! the plate and of the stiffeners - is a sum of products of one matrix in x
//! and one in y. So there is one assembly, [`assemble`], and each analysis only
//! lists its products.

use super::boundary::{Boundary, Product};
use crate::mathtools::SquareMatrix;

/// `coefficient * x[p][i] * y[q][j]` at row `p n + q`, column `i n + j`.
/// (p, q) is the variation, (i, j) the displacement.
pub struct Term {
    pub coefficient: f64,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

/// Sums up symmetric products. Only the sum has to be symmetric, not each
/// product: [`plate_stiffness`] lists the mixed ones with their mirror image.
pub fn assemble(terms: &[Term], m: usize, n: usize) -> SquareMatrix {
    let mut matrix = SquareMatrix::zeros(m * n);
    let terms: Vec<&Term> = terms.iter().filter(|term| term.coefficient != 0.0).collect();
    let mut factors: Vec<(f64, &[f64])> = Vec::with_capacity(terms.len());
    for p in 0..m {
        for i in 0..=p {
            factors.clear();
            factors.extend(
                terms
                    .iter()
                    .map(|term| (term.coefficient * term.x[p * m + i], &term.y[..]))
                    .filter(|(factor, _)| *factor != 0.0),
            );
            for q in 0..n {
                let row = &mut matrix.row_mut(p * n + q)[i * n..(i + 1) * n];
                for (factor, y) in &factors {
                    for (value, y) in row.iter_mut().zip(&y[q * n..(q + 1) * n]) {
                        *value += factor * y;
                    }
                }
            }
        }
    }
    for row in 0..m * n {
        for column in 0..row {
            let value = matrix[(row, column)];
            matrix[(column, row)] = value;
        }
    }
    matrix
}

pub fn transposed(matrix: &[f64], n: usize) -> Vec<f64> {
    (0..n * n).map(|at| matrix[(at % n) * n + at / n]).collect()
}

/// The products of the plate's bending energy. Port of Mechanical/Plate.java
/// `addStiffness`.
pub fn plate_stiffness(d: &[[f64; 3]; 3], bx: &Boundary, by: &Boundary) -> Vec<Term> {
    let (m, n) = (bx.terms(), by.terms());
    let x = |product| bx.integrals(product);
    let y = |product| by.integrals(product);
    let term = |coefficient, x, y| Term { coefficient, x, y };
    let mut terms = vec![
        term(d[0][0], x(Product::Dx2Dx2), y(Product::XX)),
        term(d[0][1], transposed(&x(Product::XDx2), m), y(Product::XDx2)),
        term(d[0][1], x(Product::XDx2), transposed(&y(Product::XDx2), n)),
        term(d[1][1], x(Product::XX), y(Product::Dx2Dx2)),
        term(4.0 * d[2][2], x(Product::DxDx), y(Product::DxDx)),
    ];
    if d[0][2] != 0.0 {
        terms.push(term(2.0 * d[0][2], transposed(&x(Product::DxDx2), m), y(Product::XDx)));
        terms.push(term(2.0 * d[0][2], x(Product::DxDx2), transposed(&y(Product::XDx), n)));
    }
    if d[1][2] != 0.0 {
        terms.push(term(2.0 * d[1][2], x(Product::XDx), transposed(&y(Product::DxDx2), n)));
        terms.push(term(2.0 * d[1][2], transposed(&x(Product::XDx), m), y(Product::DxDx2)));
    }
    terms
}

/// How a sampled displacement field is scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceScale {
    /// Divide by the peak magnitude. For a buckling mode, which has no
    /// amplitude of its own - only a shape.
    Normalised,
    /// Leave the values as they are. For a deformation, where the amplitude
    /// IS the answer.
    Absolute,
}

/// Evaluates a Ritz coefficient grid into a displacement field on a regular
/// grid over the plate. Rows run along y, columns along x.
///
/// `coefficients[i][j]` belongs to the shape-function pair (i in x, j in y),
/// which is the layout both the eigenvector reshaping and the linear solve
/// produce.
// Same as add_geometric_stiffness: the arguments are the plate, its edges and
// the sampling resolution, and a struct for them would be a struct with one
// call site.
#[allow(clippy::too_many_arguments)]
pub fn surface(
    coefficients: &[Vec<f64>],
    length: f64,
    width: f64,
    bx: &Boundary,
    by: &Boundary,
    nx_samples: usize,
    ny_samples: usize,
    scale: SurfaceScale,
) -> Vec<Vec<f64>> {
    let mut field = derivative_field(
        coefficients,
        length,
        width,
        bx,
        by,
        nx_samples,
        ny_samples,
        Derivative::Value,
        Derivative::Value,
    );

    let peak = field.iter().flatten().fold(0.0f64, |acc, v| acc.max(v.abs()));
    if peak > 0.0 {
        for v in field.iter_mut().flatten() {
            // On a held edge only the rounding of the terms is left.
            if v.abs() < 1.0e-13 * peak {
                *v = 0.0;
            }
            if scale == SurfaceScale::Normalised {
                *v /= peak;
            }
        }
    }

    field
}

/// Which derivative of the shape functions one direction contributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Derivative {
    Value,
    First,
    Second,
}

/// The coefficient grid evaluated with the requested derivative in each
/// direction: `(Value, Value)` is the deflection, `(Second, Value)` is w_xx,
/// `(First, First)` is w_xy.
///
/// One function for all of them because the expensive part - evaluating every
/// shape function at every station, so the calls happen `m + n`
/// times per grid line instead of `m * n` times per point - is the same
/// whichever derivative is wanted, and three copies of that loop is three
/// places for a transposed index to hide.
///
/// Rows run along y, columns along x, as everywhere else in this crate.
#[allow(clippy::too_many_arguments)]
pub fn derivative_field(
    coefficients: &[Vec<f64>],
    length: f64,
    width: f64,
    bx: &Boundary,
    by: &Boundary,
    nx_samples: usize,
    ny_samples: usize,
    dx: Derivative,
    dy: Derivative,
) -> Vec<Vec<f64>> {
    let m = coefficients.len();
    let n = coefficients.first().map_or(0, |row| row.len());

    let xs = shape_stations(bx, m, length, nx_samples, dx);
    let ys = shape_stations(by, n, width, ny_samples, dy);

    // First along y, then along x: the sum over all m n terms per point would
    // cost ten times as much.
    let mut field = vec![vec![0.0f64; nx_samples]; ny_samples];
    for (sy, line) in field.iter_mut().enumerate() {
        for (xrow, a) in xs.iter().zip(coefficients) {
            let factor: f64 = a.iter().zip(&ys).map(|(a, yrow)| a * yrow[sy]).sum();
            for (value, xv) in line.iter_mut().zip(xrow) {
                *value += factor * xv;
            }
        }
    }
    field
}

fn shape_stations(
    b: &Boundary,
    terms: usize,
    span: f64,
    samples: usize,
    d: Derivative,
) -> Vec<Vec<f64>> {
    (0..terms)
        .map(|i| {
            (0..samples)
                .map(|s| {
                    let x = span * s as f64 / (samples - 1).max(1) as f64;
                    match d {
                        Derivative::Value => b.wx(i, x),
                        Derivative::First => b.wdx(i, x),
                        Derivative::Second => b.wdx2(i, x),
                    }
                })
                .collect()
        })
        .collect()
}
