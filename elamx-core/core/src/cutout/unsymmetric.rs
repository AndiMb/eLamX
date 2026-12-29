//! The complex potentials for a hole in an UNSYMMETRIC laminate.
//! Reference: eLamX2/.../cutout/UnsymHoleQuantities.java and UnsymPotentials.java
//!
//! Ukadgaonker & Rao again, *A general solution for stress resultants and
//! moments around holes in unsymmetric laminates*. Where the symmetric problem
//! splits cleanly into a force half and a moment half, here the B matrix ties
//! them together and there is one problem with twice the unknowns: an
//! eighth-degree characteristic equation instead of two quartics, four
//! potentials instead of two, and six coupled resultants at every point.

// The papers index their matrices by component; an iterator over rows would
// hide which index an expression means.
#![allow(clippy::needless_range_loop)]

use crate::mathtools::{roots, Complex, Matrix};

use super::potential::{Mapping, Potentials};
use super::symmetric::CutoutError;

/// The relative distance below which two roots count as one.
const MIN_ROOT_DISTANCE: f64 = 1.0e-3;

/// Everything the unsymmetric solution needs from the laminate.
#[derive(Debug, Clone)]
pub struct UnsymQuantities {
    pub s: [Complex; 4],
    pub p: [Complex; 4],
    pub q: [Complex; 4],
    /// The six resultants of each potential, a row per resultant: `n_x`,
    /// `n_y`, `n_xy`, `m_x`, `m_y`, `m_xy` - the paper's `c` to `h`.
    pub rows: [[Complex; 4]; 6],
    /// Two of the roots coincide.
    multiple_root: bool,
}

/// The ordering eLamX sorts its four characteristic roots into.
///
/// `Complex.compareTo` orders by DESCENDING magnitude of the real part, then of
/// the imaginary part. Nothing depends on it but the order in which the raw
/// data lists the roots.
fn java_order(a: &Complex, b: &Complex) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let by_re = b.re.abs().partial_cmp(&a.re.abs()).unwrap_or(Ordering::Equal);
    if by_re != Ordering::Equal {
        return by_re;
    }
    b.im.abs().partial_cmp(&a.im.abs()).unwrap_or(Ordering::Equal)
}

/// The constants of the laminate: one set, or two whose results are averaged.
///
/// Where two roots coincide - `[0/45/-45/90]` has an isotropic A matrix, and an
/// isotropic plate the double root `i` - the potentials are not independent and
/// the systems built on them singular. Two sets for a stiffness changed a
/// little up and a little down are solved instead; in their mean only an error
/// of the order of the change squared is left.
pub fn quantities(abd: &Matrix) -> Result<Vec<UnsymQuantities>, CutoutError> {
    let plain = quantities_for(abd, 0.0)?;
    if !plain.multiple_root {
        return Ok(vec![plain]);
    }
    let mut disturbance = 1.0e-3;
    loop {
        let sets =
            vec![quantities_for(abd, disturbance)?, quantities_for(abd, -disturbance)?];
        disturbance *= 2.0;
        if !sets.iter().any(|set| set.multiple_root) || disturbance >= 1.0e-2 {
            return Ok(sets);
        }
    }
}

/// The characteristic roots and the coefficients built on them, for A11
/// changed by `disturbance` and D11 by minus twice as much, relatively.
fn quantities_for(abd: &Matrix, disturbance: f64) -> Result<UnsymQuantities, CutoutError> {
    let mut abd = abd.clone();
    abd[0][0] *= 1.0 + disturbance;
    abd[3][3] *= 1.0 - 2.0 * disturbance;
    let block = |row: usize, col: usize| -> [[f64; 3]; 3] {
        std::array::from_fn(|i| std::array::from_fn(|j| abd[row + i][col + j]))
    };
    let (a, b, d) = (block(0, 0), block(0, 3), block(3, 3));

    // (A.3)
    let r = [
        a[2][2] * b[0][0] - a[0][2] * b[0][2],
        2.0 * a[2][2] * b[0][2] + 2.0 * a[1][2] * b[0][0]
            - a[0][2] * b[0][1]
            - 2.0 * a[0][2] * b[2][2]
            - a[0][1] * b[0][2],
        a[1][1] * b[0][0] + 5.0 * a[1][2] * b[0][2]
            - 3.0 * a[0][2] * b[1][2]
            - a[0][1] * b[0][1]
            - 2.0 * a[0][1] * b[2][2],
        -2.0 * a[2][2] * b[1][2] + a[1][2] * b[0][1] + 2.0 * a[1][2] * b[2][2]
            + 3.0 * a[1][1] * b[0][2]
            - a[0][2] * b[1][1]
            - 3.0 * a[0][1] * b[1][2],
        -a[1][2] * b[1][2] + a[1][1] * b[0][1] + 2.0 * a[1][1] * b[2][2]
            - a[0][1] * b[1][1]
            - a[2][2] * b[1][1],
        a[1][1] * b[1][2] - a[1][2] * b[1][1],
    ];

    let s_coef = [
        a[0][0] * b[0][2] - a[0][2] * b[0][0],
        a[0][0] * b[0][1] + 2.0 * a[0][0] * b[2][2]
            - a[0][2] * b[0][2]
            - a[0][1] * b[0][0]
            - a[2][2] * b[0][0],
        3.0 * a[0][0] * b[1][2] + a[0][2] * b[0][1] + 2.0 * a[0][2] * b[2][2]
            - 2.0 * a[2][2] * b[0][2]
            - 3.0 * a[0][1] * b[0][2]
            - a[1][2] * b[0][0],
        a[0][0] * b[1][1] + 5.0 * a[0][2] * b[1][2]
            - a[0][1] * b[0][1]
            - 2.0 * a[0][1] * b[2][2]
            - 3.0 * a[1][2] * b[0][2],
        2.0 * a[0][2] * b[1][1] + 2.0 * a[2][2] * b[1][2]
            - a[0][1] * b[1][2]
            - a[1][2] * b[0][1]
            - 2.0 * a[1][2] * b[2][2],
        a[2][2] * b[1][1] - a[1][2] * b[1][2],
    ];

    let t = [
        a[0][0] * a[2][2] - a[0][2] * a[0][2],
        2.0 * a[0][0] * a[1][2] - 2.0 * a[0][1] * a[0][2],
        2.0 * a[0][2] * a[1][2] + a[0][0] * a[1][1]
            - a[0][1] * a[0][1]
            - 2.0 * a[0][1] * a[2][2],
        2.0 * a[0][2] * a[1][1] - 2.0 * a[0][1] * a[1][2],
        a[1][1] * a[2][2] - a[1][2] * a[1][2],
    ];

    // (A.2) - the eighth-degree characteristic polynomial, ascending.
    let bb = |i: usize, j: usize| b[i][j];
    let q_poly = [
        bb(0, 0) * r[0] + bb(0, 2) * s_coef[0] - d[0][0] * t[0],
        bb(0, 0) * r[1] + 3.0 * bb(0, 2) * r[0] + bb(0, 2) * s_coef[1]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * s_coef[0]
            - d[0][0] * t[1]
            - 4.0 * d[0][2] * t[0],
        bb(0, 0) * r[2]
            + 3.0 * bb(0, 2) * r[1]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * r[0]
            + bb(0, 2) * s_coef[2]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * s_coef[1]
            + 3.0 * bb(1, 2) * s_coef[0]
            - d[0][0] * t[2]
            - 4.0 * d[0][2] * t[1]
            - (2.0 * d[0][1] + 4.0 * d[2][2]) * t[0],
        bb(0, 0) * r[3]
            + 3.0 * bb(0, 2) * r[2]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * r[1]
            + bb(1, 2) * r[0]
            + bb(0, 2) * s_coef[3]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * s_coef[2]
            + 3.0 * bb(1, 2) * s_coef[1]
            + bb(1, 1) * s_coef[0]
            - d[0][0] * t[3]
            - 4.0 * d[0][2] * t[2]
            - (2.0 * d[0][1] + 4.0 * d[2][2]) * t[1]
            - 4.0 * d[1][2] * t[0],
        bb(0, 0) * r[4]
            + 3.0 * bb(0, 2) * r[3]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * r[2]
            + bb(1, 2) * r[1]
            + bb(0, 2) * s_coef[4]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * s_coef[3]
            + 3.0 * bb(1, 2) * s_coef[2]
            + bb(1, 1) * s_coef[1]
            - d[0][0] * t[4]
            - 4.0 * d[0][2] * t[3]
            - (2.0 * d[0][1] + 4.0 * d[2][2]) * t[2]
            - 4.0 * d[1][2] * t[1]
            - d[1][1] * t[0],
        bb(0, 0) * r[5]
            + 3.0 * bb(0, 2) * r[4]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * r[3]
            + bb(1, 2) * r[2]
            + bb(0, 2) * s_coef[5]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * s_coef[4]
            + 3.0 * bb(1, 2) * s_coef[3]
            + bb(1, 1) * s_coef[2]
            - 4.0 * d[0][2] * t[4]
            - (2.0 * d[0][1] + 4.0 * d[2][2]) * t[3]
            - 4.0 * d[1][2] * t[2]
            - d[1][1] * t[1],
        3.0 * bb(0, 2) * r[5]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * r[4]
            + bb(1, 2) * r[3]
            + (bb(0, 1) + 2.0 * bb(2, 2)) * s_coef[5]
            + 3.0 * bb(1, 2) * s_coef[4]
            + bb(1, 1) * s_coef[3]
            - (2.0 * d[0][1] + 4.0 * d[2][2]) * t[4]
            - 4.0 * d[1][2] * t[3]
            - d[1][1] * t[2],
        (bb(0, 1) + 2.0 * bb(2, 2)) * r[5] + bb(1, 2) * r[4] + 3.0 * bb(1, 2) * s_coef[5]
            + bb(1, 1) * s_coef[4]
            - 4.0 * d[1][2] * t[4]
            - d[1][1] * t[3],
        bb(1, 2) * r[5] + bb(1, 1) * s_coef[5] - d[1][1] * t[4],
    ];

    // (A.1)
    let all = roots(&q_poly).map_err(CutoutError::Roots)?;
    let mut s: [Complex; 4] = [all[0], all[2], all[4], all[6]];
    if !s.iter().all(|z| z.im > 0.0) {
        return Err(CutoutError::RealCharacteristicRoot);
    }
    s.sort_by(java_order);
    let multiple_root = (0..4).any(|i| {
        (i + 1..4).any(|j| (s[i] - s[j]).abs() < MIN_ROOT_DISTANCE * s[i].abs())
    });

    // (A.4)
    let horner = |coefficients: &[f64], x: Complex| {
        coefficients.iter().rev().fold(Complex::ZERO, |acc, c| acc * x + *c)
    };
    let p = s.map(|s| horner(&r, s) / horner(&t, s));
    let q = s.map(|s| horner(&s_coef, s) / horner(&t, s));

    // (17) - the ABD matrix turns each potential into its six resultants.
    let mut rows = [[Complex::ZERO; 4]; 6];
    for i in 0..4 {
        let v = [
            p[i],
            q[i] * s[i],
            p[i] * s[i] + q[i],
            Complex::real(-1.0),
            -(s[i] * s[i]),
            s[i] * -2.0,
        ];
        for (row, stiffness) in rows.iter_mut().zip(&abd) {
            row[i] = v.iter().zip(stiffness).fold(Complex::ZERO, |acc, (v, k)| acc + *v * *k);
        }
    }

    Ok(UnsymQuantities { s, p, q, rows, multiple_root })
}

/// The potentials of one set of constants.
pub fn potentials(
    quantities: &UnsymQuantities,
    loads: &[f64; 6],
    mapping: &Mapping,
) -> Result<Potentials, CutoutError> {
    let s = &quantities.s;
    let [_, n_y, n_xy, _, m_y, m_xy] = &quantities.rows;

    // (56)
    let boundary = [
        n_xy.to_vec(),
        n_y.to_vec(),
        m_y.to_vec(),
        (0..4).map(|j| m_xy[j] * 2.0 + s[j] * m_y[j]).collect(),
    ];
    // (57): what the far field leaves on the edge. The equilibrium of each
    // potential (n_x + s n_xy = 0, n_xy + s n_y = 0, m_x + 2 s m_xy + s^2 m_y = 0)
    // turns the paper's sums over the first-stage potentials into the loads.
    let traction = [
        Complex::new(loads[2], -loads[0]) * 0.5,
        Complex::new(loads[1], -loads[2]) * 0.5,
        Complex::new(loads[4], -loads[5]) * 0.5,
        Complex::new(loads[5], -loads[3]) * 0.5,
    ];
    let free = [Complex::ZERO, Complex::ZERO, Complex::new(0.0, 0.5), Complex::real(0.5)];
    let rows = quantities.rows.iter().map(|row| row.iter().map(|c| *c * 2.0).collect()).collect();
    Potentials::solve(s.to_vec(), &boundary, &traction, Some(&free), rows, mapping)
}
