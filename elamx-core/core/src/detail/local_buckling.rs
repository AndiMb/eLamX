//! Buckling load of a long wall under compression along it, as force per width.
//! Reference: eLamX2/Profile/src/de/elamx/profile/LocalBuckling.java
//!
//! The coupling of bending and twisting (D16, D26) is included. For laminates
//! with plies at an angle the usual formula without it would be some percent on
//! the unsafe side.

use crate::clt::CltLaminate;
use std::f64::consts::PI;

/// Gives six digits. Because of D16 and D26 a sine series would need well over
/// a hundred terms.
const TERMS: usize = 8;
type Square = [[f64; TERMS]; TERMS];
type Polynomial = [f64; TERMS + 2];

/// Both long edges simply supported, without D16 and D26.
pub(super) fn both_edges_orthotropic(d: &[Vec<f64>], b: f64) -> f64 {
    2.0 * PI * PI / (b * b) * ((d[0][0] * d[1][1]).sqrt() + d[0][1] + 2.0 * d[2][2])
}

/// One edge simply supported, one free, ends simply supported, without D16 and
/// D26.
pub(super) fn one_edge_orthotropic(d: &[Vec<f64>], b: f64, length: f64) -> f64 {
    12.0 * d[2][2] / (b * b) + PI * PI * d[0][0] / (length * length)
}

/// One edge simply supported, one free. There is no moment across the free
/// edge, so the compliances apply; the result is on the safe side.
pub(super) fn one_edge(laminate: &CltLaminate, b: f64, length: f64) -> f64 {
    let compliance = laminate.abd_inv_matrix();
    12.0 / (compliance[5][5] * b * b) + PI * PI / (compliance[3][3] * length * length)
}

fn integrate(f: &Polynomial, g: &Polynomial) -> f64 {
    let mut sum = 0.0;
    for (i, fi) in f.iter().enumerate() {
        for j in (i % 2..g.len()).step_by(2) {
            sum += 2.0 * fi * g[j] / (i + j + 1) as f64;
        }
    }
    sum
}

fn differentiate(f: &Polynomial) -> Polynomial {
    let mut derivative = [0.0; TERMS + 2];
    for i in 1..f.len() {
        derivative[i - 1] = i as f64 * f[i];
    }
    derivative
}

/// Both long edges simply supported, infinitely long: polynomials across, waves
/// that may run obliquely along.
pub(super) struct Strip {
    // Integrals over -1 to 1 of products of the functions and their
    // derivatives.
    first: Square,
    second: Square,
    value_first: Square,
    second_first: Square,
}

impl Strip {
    pub(super) fn new() -> Self {
        // (1 - x^2) x^j, made orthonormal: so it stays an ordinary eigenvalue
        // problem, and even and odd functions stay apart.
        let mut basis: Vec<Polynomial> = Vec::with_capacity(TERMS);
        for j in 0..TERMS {
            let mut f = [0.0; TERMS + 2];
            f[j] = 1.0;
            f[j + 2] = -1.0;
            // Twice, for the rounding errors to vanish.
            for _ in 0..2 {
                for other in &basis {
                    let part = integrate(&f, other);
                    f.iter_mut().zip(other).for_each(|(value, o)| *value -= part * o);
                }
            }
            let norm = integrate(&f, &f).sqrt();
            basis.push(f.map(|value| value / norm));
        }
        let first: Vec<Polynomial> = basis.iter().map(differentiate).collect();
        let second: Vec<Polynomial> = first.iter().map(differentiate).collect();
        let table = |f: &[Polynomial], g: &[Polynomial]| -> Square {
            std::array::from_fn(|i| std::array::from_fn(|j| integrate(&f[i], &g[j])))
        };
        Strip {
            first: table(&first, &first),
            second: table(&second, &second),
            value_first: table(&basis, &first),
            second_first: table(&second, &first),
        }
    }

    pub(super) fn buckling_load(&self, d: &[Vec<f64>], b: f64) -> f64 {
        const STEP: f64 = 0.05;
        let load = |x: f64| self.load(d, b, x.exp());
        let center = (PI / b * (d[1][1] / d[0][0]).powf(0.25)).ln();
        let (mut min, mut best) = (f64::INFINITY, 0.0);
        for i in -24..=24 {
            let value = load(center + f64::from(i) * STEP);
            if value < min {
                (min, best) = (value, f64::from(i));
            }
        }
        // Golden section around the best one.
        let mut low = center + (best - 1.0) * STEP;
        let mut high = center + (best + 1.0) * STEP;
        let ratio = (5.0f64.sqrt() - 1.0) / 2.0;
        let mut x1 = high - ratio * (high - low);
        let mut x2 = low + ratio * (high - low);
        let (mut f1, mut f2) = (load(x1), load(x2));
        for _ in 0..30 {
            if f1 < f2 {
                high = x2;
                (x2, f2) = (x1, f1);
                x1 = high - ratio * (high - low);
                f1 = load(x1);
            } else {
                low = x1;
                (x1, f1) = (x2, f2);
                x2 = low + ratio * (high - low);
                f2 = load(x2);
            }
        }
        min.min(f1).min(f2)
    }

    /// Smallest load for waves of the wave number `k`.
    fn load(&self, d: &[Vec<f64>], b: f64, k: f64) -> f64 {
        let k2 = k * k;
        let s = 2.0 / b;
        let s2 = s * s;
        smallest_eigenvalue(std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                if (i + j) % 2 == 0 {
                    2.0 * (d[0][1] + 2.0 * d[2][2]) * s2 * self.first[i][j]
                        + d[1][1] * s2 * s2 / k2 * self.second[i][j]
                        + if i == j { d[0][0] * k2 } else { 0.0 }
                } else {
                    // Shifting the odd functions by a quarter wave makes the
                    // hermitian matrix real.
                    let (even, odd) = if i % 2 == 0 { (i, j) } else { (j, i) };
                    4.0 * d[0][2] * k * s * self.value_first[even][odd]
                        - 2.0 * d[1][2] * s2 * s / k * (self.second_first[even][odd] - self.second_first[odd][even])
                }
            })
        }))
    }
}

/// Jacobi's method for a symmetric matrix.
#[allow(clippy::needless_range_loop)] // two rows and two columns at a time
fn smallest_eigenvalue(mut a: Square) -> f64 {
    for _ in 0..50 {
        let (mut off, mut diagonal) = (0.0, 0.0);
        for p in 0..TERMS {
            diagonal += a[p][p] * a[p][p];
            for q in p + 1..TERMS {
                off += a[p][q] * a[p][q];
            }
        }
        // Also ends when something is not a number.
        if !(off > 1.0e-28 * diagonal) {
            break;
        }
        for p in 0..TERMS {
            for q in p + 1..TERMS {
                if a[p][q] == 0.0 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = if theta >= 0.0 { 1.0 } else { -1.0 } / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for i in 0..TERMS {
                    let (x, y) = (a[i][p], a[i][q]);
                    a[i][p] = c * x - s * y;
                    a[i][q] = s * x + c * y;
                }
                for i in 0..TERMS {
                    let (x, y) = (a[p][i], a[q][i]);
                    a[p][i] = c * x - s * y;
                    a[q][i] = s * x + c * y;
                }
            }
        }
    }
    (0..TERMS).fold(f64::INFINITY, |min, i| if a[i][i].is_nan() { f64::NAN } else { min.min(a[i][i]) })
}
