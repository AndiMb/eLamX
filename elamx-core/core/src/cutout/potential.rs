//! What the symmetric and the unsymmetric solution have in common: the
//! boundary conditions on the hole, the potentials that meet them, and their
//! evaluation along the edge.
//! Reference: eLamX2/.../cutout/HoleQuantities.java, SymStressFunction.java and
//! UnsymPotentials.java
//!
//! Every resultant is the far-field one plus a disturbance that the hole
//! causes, and the disturbance alone has to cancel the traction the far field
//! would leave on the edge. Its potentials have the derivatives
//!
//! ```text
//!     phi_j'(zeta) = ( alpha_j / zeta^2 + beta_j S ) / w_j(zeta),
//!     S = sum_k k m_k / zeta^(k+1)
//! ```
//!
//! with `w_j` the derivative of the mapping as root `j` sees it, and `alpha`
//! and `beta` from one small linear system.
//!
//! **Where this is shorter than the papers and the original.** They write the
//! far field as potentials too - a set of constants chosen by a side condition
//! - and take the traction on the edge from those. The constants can only enter
//! through the resultants they add up to, which are the loads themselves; so
//! the traction is written down from the loads directly here. Same numbers,
//! and the side condition's own singularities (a denominator
//! `(r2-r1)^2 + i2^2 - i1^2` in the force problem, a 3x3 determinant in the
//! moment problem, a 7x7 system in the coupled one) are gone with it.

use crate::mathtools::{complex, Complex};

use super::geometry::CutoutGeometry;
use super::symmetric::CutoutError;

/// The mapping of one hole, with its coefficients worked out once.
#[derive(Debug, Clone)]
pub struct Mapping {
    constants: Vec<f64>,
}

/// The mapping at one parameter angle.
#[derive(Debug, Clone, Copy)]
pub struct EdgePoint {
    /// Direction of the position vector in the plate, in degrees.
    pub alpha: f64,
    /// Direction of the normal of the edge as (cos, sin). The same as `alpha`
    /// only on a circle.
    pub normal: (f64, f64),
    /// `1 / zeta^2`
    zeta_m2: Complex,
    /// `sum_k k m_k / zeta^(k+1)`
    sum: Complex,
    /// `sum_k k m_k zeta^(k-1)`
    sum_positive: Complex,
}

impl Mapping {
    pub fn new(geometry: &CutoutGeometry) -> Self {
        Mapping { constants: geometry.constants() }
    }

    pub fn constants(&self) -> &[f64] {
        &self.constants
    }

    pub fn at(&self, theta_deg: f64) -> EdgePoint {
        let (sin, cos) = theta_deg.to_radians().sin_cos();
        let zeta = Complex::new(cos, sin);
        let inverse = zeta.conj();

        // Horner in 1/zeta: position and derivative in one pass, instead of a
        // power per term. zeta lies on the unit circle, so nothing is lost.
        let mut position = Complex::ZERO;
        let mut slope = Complex::ZERO;
        for (k, m) in self.constants.iter().enumerate().skip(1).rev() {
            position = (position + *m) * inverse;
            slope = (slope + k as f64 * m) * inverse;
        }
        let position = zeta + position;
        let sum = slope * inverse;
        // On the unit circle zeta^(k-1) is the conjugate of zeta^2 / zeta^(k+1).
        let sum_positive = (sum * zeta * zeta).conj();

        // The direction of the normal is zeta dz/dzeta.
        let normal = zeta * (Complex::ONE - sum);
        let length = normal.abs();

        // atan2 knows the angle up to a full turn; the parameter angle says
        // which one, so that the loop runs from 0 to 360 and closes there.
        let direct = position.im.atan2(position.re).to_degrees();
        let alpha = direct + 360.0 * ((theta_deg - direct) / 360.0).round();

        EdgePoint {
            alpha,
            normal: (normal.re / length, normal.im / length),
            zeta_m2: inverse * inverse,
            sum,
            sum_positive,
        }
    }
}

/// The mapping constants of one characteristic root, [1](7) and [2](26).
pub fn mapping_constants(s: Complex) -> (Complex, Complex) {
    (Complex::new(1.0 - s.im, s.re), Complex::new(1.0 + s.im, -s.re))
}

/// The disturbance potentials of one problem.
#[derive(Debug, Clone)]
pub struct Potentials {
    /// The characteristic roots from the upper half plane.
    pub s: Vec<Complex>,
    pub a: Vec<Complex>,
    pub b: Vec<Complex>,
    pub alpha: Vec<Complex>,
    pub beta: Vec<Complex>,
    /// What each potential adds to each resultant: a row per resultant.
    pub rows: Vec<Vec<Complex>>,
}

impl Potentials {
    /// Solves the boundary conditions.
    ///
    /// `traction` holds the right-hand sides `r` of `boundary x = r` for the
    /// `1/zeta` part; the part that goes with the mapping series is their
    /// conjugate. `free` is the right-hand side that one real constant may
    /// scale freely (see [`deflection_jump`]), or `None` where there is none.
    pub fn solve(
        s: Vec<Complex>,
        boundary: &[Vec<Complex>],
        traction: &[Complex],
        free: Option<&[Complex]>,
        rows: Vec<Vec<Complex>>,
        mapping: &Mapping,
    ) -> Result<Self, CutoutError> {
        let (a, b): (Vec<_>, Vec<_>) = s.iter().map(|s| mapping_constants(*s)).unzip();

        // Rows of forces beside rows of moments: brought to one size before
        // the elimination compares them.
        let scale: Vec<f64> = boundary
            .iter()
            .map(|row| row.iter().fold(0.0f64, |m, c| m.max(c.abs())))
            .collect();
        if scale.iter().any(|m| !(*m > 0.0) || !m.is_finite()) {
            return Err(CutoutError::SingularSystem);
        }
        let matrix: Vec<Vec<Complex>> = boundary
            .iter()
            .zip(&scale)
            .map(|(row, m)| row.iter().map(|c| *c / *m).collect())
            .collect();
        let solve = |r: &[Complex], conjugate: bool| {
            let rhs: Vec<Complex> = r
                .iter()
                .zip(&scale)
                .map(|(c, m)| if conjugate { c.conj() / *m } else { *c / *m })
                .collect();
            complex::solve(&matrix, &rhs).ok_or(CutoutError::SingularSystem)
        };

        let mut alpha = solve(traction, false)?;
        let mut beta = solve(traction, true)?;
        if let Some(free) = free {
            let d_alpha = solve(free, false)?;
            let d_beta = solve(free, true)?;
            let m = mapping.constants();
            let per_unit = deflection_jump(&d_alpha, &d_beta, &a, &b, m);
            let c = -deflection_jump(&alpha, &beta, &a, &b, m) / per_unit;
            if !c.is_finite() {
                return Err(CutoutError::SingularSystem);
            }
            for i in 0..alpha.len() {
                alpha[i] = alpha[i] + d_alpha[i] * c;
                beta[i] = beta[i] + d_beta[i] * c;
            }
        }
        Ok(Potentials { s, a, b, alpha, beta, rows })
    }

    /// The derivative of potential `j` at one point of the edge.
    pub fn derivative(&self, j: usize, point: &EdgePoint) -> Complex {
        // (6), differentiated with respect to zeta.
        let w = (self.a[j] * (point.sum_positive - point.zeta_m2)
            + self.b[j] * (Complex::ONE - point.sum))
            * 0.5;
        (self.alpha[j] * point.zeta_m2 + self.beta[j] * point.sum) / w
    }

    /// Adds what the hole changes to the resultants, `share` times.
    pub fn add_to(&self, resultants: &mut [f64], point: &EdgePoint, share: f64) {
        for j in 0..self.s.len() {
            let phi = self.derivative(j, point);
            for (value, row) in resultants.iter_mut().zip(&self.rows) {
                *value += (row[j].re * phi.re - row[j].im * phi.im) * share;
            }
        }
    }
}

/// The jump of the deflection `w` once around the hole, up to a constant
/// factor.
///
/// The conditions for the moments on a free edge, integrated, leave a real
/// constant `c` open: `c x` and `-c y` on their right-hand sides. It has to be
/// the one for which this jump vanishes (Lekhnitskii, *Anisotropic Plates*);
/// the papers leave it out, and with it the plate would be torn at the hole.
fn deflection_jump(alpha: &[Complex], beta: &[Complex], a: &[Complex], b: &[Complex], m: &[f64]) -> f64 {
    let m1 = m.get(1).copied().unwrap_or(0.0);
    let squares: f64 = m.iter().enumerate().map(|(k, m)| k as f64 * m * m).sum();
    // The residue of the second-stage potential times the mapping's derivative.
    (0..alpha.len())
        .fold(Complex::ZERO, |sum, j| {
            sum + alpha[j] * (b[j] + a[j] * m1) + beta[j] * (b[j] * m1 + a[j] * squares)
        })
        .im
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Horner pass against the definition, term by term.
    #[test]
    fn the_mapping_is_the_series_it_stands_for() {
        let geometry = CutoutGeometry::Rectangular { a: 3.0, b: 1.0, terms: 9 };
        let mapping = Mapping::new(&geometry);
        for theta in [0.0, 13.0, 90.0, 201.5, 270.0, 360.0] {
            let point = mapping.at(theta);
            let t = f64::to_radians(theta);
            let zeta = Complex::new(t.cos(), t.sin());
            let (mut sum, mut positive, mut z) = (Complex::ZERO, Complex::ZERO, zeta);
            for (k, m) in mapping.constants().iter().enumerate().skip(1) {
                sum = sum + zeta.powi(-(k as i32) - 1) * (k as f64 * m);
                positive = positive + zeta.powi(k as i32 - 1) * (k as f64 * m);
                z = z + zeta.powi(-(k as i32)) * *m;
            }
            assert!((point.sum - sum).abs() < 1e-14, "{theta}");
            assert!((point.sum_positive - positive).abs() < 1e-14, "{theta}");
            let (sin, cos) = point.alpha.to_radians().sin_cos();
            assert!((cos * z.im - sin * z.re).abs() < 1e-13, "{theta}");
            assert!(cos * z.re + sin * z.im > 0.0, "{theta}");
        }
        assert_eq!(mapping.at(0.0).alpha, 0.0);
        assert!((mapping.at(360.0).alpha - 360.0).abs() < 1e-12);
    }

    /// The normal is square to the edge, which the position vector is not.
    #[test]
    fn the_normal_is_square_to_the_edge() {
        let mapping = Mapping::new(&CutoutGeometry::Elliptical { a: 3.0, b: 1.0 });
        let position = |theta: f64| {
            let t = theta.to_radians();
            // z = zeta + m1/zeta with m1 = 1/2
            (1.5 * t.cos(), 0.5 * t.sin())
        };
        for theta in [10.0, 45.0, 130.0, 300.0] {
            let (x0, y0) = position(theta - 1e-4);
            let (x1, y1) = position(theta + 1e-4);
            let (nx, ny) = mapping.at(theta).normal;
            let along = ((x1 - x0) * nx + (y1 - y0) * ny) / (x1 - x0).hypot(y1 - y0);
            assert!(along.abs() < 1e-6, "{theta}: {along}");
        }
    }
}
