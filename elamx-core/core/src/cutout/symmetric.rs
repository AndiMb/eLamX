//! The complex potentials for a hole in a SYMMETRIC laminate.
//! Reference: eLamX2/.../cutout/SymHoleQuantitiesForce.java and
//! SymHoleQuantitiesMoment.java
//!
//! A symmetric stack has no B matrix, so stretching and bending do not talk to
//! each other and the hole can be solved twice over: once for the force
//! resultants and once for the moments, from two papers by Ukadgaonker and Rao
//! that share a structure and almost nothing else.
//!
//! Both end at the same place, a pair of [`Potentials`].

use crate::mathtools::{roots, Complex, Matrix, RootError};

use super::potential::{Mapping, Potentials};

/// The two roots the theory wants, out of the four the quartic has.
///
/// The quartic of a real anisotropic plate has no real roots: they come as two
/// conjugate pairs, and the potentials are built on the two from the upper half
/// plane. `roots` returns each pair together with that one first, so taking
/// every second root is exactly the selection - and the same one the Java
/// makes with `roots[i*2]`.
fn upper_half_pair(coefficients: [f64; 5]) -> Result<[Complex; 2], CutoutError> {
    let all = roots(&coefficients).map_err(CutoutError::Roots)?;
    let s = [all[0], all[2]];
    if !(s[0].im > 0.0 && s[1].im > 0.0) {
        return Err(CutoutError::RealCharacteristicRoot);
    }
    Ok(separate_double_root(s))
}

/// Pulls a double root apart - an isotropic plate has one - because the linear
/// systems built on two equal ones are singular.
///
/// The mean of the two stays where it was, so what this costs the result is of
/// the order of the distance squared.
fn separate_double_root(s: [Complex; 2]) -> [Complex; 2] {
    let delta = 1.0e-4 * s[0].abs();
    if (s[0] - s[1]).abs() < 2.0 * delta {
        let mean = (s[0] + s[1]) * 0.5;
        [mean + Complex::new(0.0, delta), mean + Complex::new(0.0, -delta)]
    } else {
        s
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CutoutError {
    Roots(RootError),
    /// The characteristic equation produced a real root.
    ///
    /// Lekhnitskii's solution needs conjugate pairs; a real root means the
    /// stiffness matrix is not one a plate could have.
    RealCharacteristicRoot,
    /// Fewer than one ply, or a stack with no thickness.
    EmptyLaminate,
    /// Not enough sample points to describe a closed contour.
    TooFewValues { values: usize },
    /// More sample points than any chart can show - a tenth of a degree is
    /// the frontend's own ceiling - and each one is a full evaluation.
    TooManyValues { values: usize, maximum: usize },
    /// The hole is longer than the mapping was fitted for.
    AspectRatioTooLarge { ratio: f64, maximum: f64 },
    /// A side, radius or semi-axis that is zero or negative.
    NonPositiveGeometry,
    /// A load that is not a number, or not a finite one.
    InvalidLoad,
    /// A linear system for the potentials came out singular.
    SingularSystem,
    /// The solution leaves forces on the free edge of the hole, or is not a
    /// number: what it says about this laminate cannot be trusted.
    ///
    /// The characteristic roots of an unsymmetric stack can lie so close
    /// together that the potentials are not independent any more. A double
    /// root is dealt with (see [`super::unsymmetric::quantities`]), and this
    /// is the check that dealing with it worked.
    LoadedEdge { residual: f64 },
}

impl std::fmt::Display for CutoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CutoutError::Roots(e) => write!(f, "{e}"),
            CutoutError::RealCharacteristicRoot => write!(
                f,
                "the characteristic equation has a real root, so this stiffness is not one a plate can have and the hole solution does not apply"
            ),
            CutoutError::EmptyLaminate => write!(f, "the laminate has no layers"),
            CutoutError::TooFewValues { values } => {
                write!(f, "a contour needs at least 5 points, got {values}")
            }
            CutoutError::TooManyValues { values, maximum } => {
                write!(f, "{values} contour points is more than the {maximum} a contour is sampled at")
            }
            CutoutError::AspectRatioTooLarge { ratio, maximum } => write!(
                f,
                "the aspect ratio {ratio} is beyond the {maximum} this hole shape is mapped for"
            ),
            CutoutError::NonPositiveGeometry => {
                write!(f, "the hole needs positive dimensions")
            }
            CutoutError::InvalidLoad => write!(f, "the loads have to be finite numbers"),
            CutoutError::SingularSystem => write!(
                f,
                "the potentials could not be solved for: the system is singular, which means this stiffness does not determine them"
            ),
            CutoutError::LoadedEdge { residual } => write!(
                f,
                "the solution does not leave the edge of the hole free of forces (relative residual {residual:.1e}), so it is not valid for this laminate"
            ),
        }
    }
}

impl std::error::Error for CutoutError {}

/// The force problem: Ukadgaonker & Rao, *A general solution for stresses
/// around holes in symmetric laminates under inplane loading*.
///
/// The rows are `n_x`, `n_y`, `n_xy`; `loads` is the full six-component
/// vector, of which only the first three are read.
pub fn force_potentials(
    a_matrix: &Matrix,
    loads: &[f64; 6],
    mapping: &Mapping,
) -> Result<Potentials, CutoutError> {
    let a = a_matrix;
    let det = a[0][0] * a[1][1] * a[2][2] - a[0][0] * a[1][2] * a[1][2]
        + 2.0 * a[0][1] * a[1][2] * a[0][2]
        - a[2][2] * a[0][1] * a[0][1]
        - a[1][1] * a[0][2] * a[0][2];

    // (A.2) the membrane compliance
    let c11 = (a[1][1] * a[2][2] - a[1][2] * a[1][2]) / det;
    let c12 = (a[0][2] * a[1][2] - a[0][1] * a[2][2]) / det;
    let c16 = (a[0][1] * a[1][2] - a[0][2] * a[1][1]) / det;
    let c22 = (a[0][0] * a[2][2] - a[0][2] * a[0][2]) / det;
    let c26 = (a[0][1] * a[0][2] - a[0][0] * a[1][2]) / det;
    let c66 = (a[0][0] * a[1][1] - a[0][1] * a[0][1]) / det;

    // (12), in ascending powers.
    let s = upper_half_pair([c22, -2.0 * c26, 2.0 * c12 + c66, -2.0 * c16, c11])?;

    // The traction the far field leaves on the edge, [1](31).
    let traction = [
        Complex::new(loads[1], -loads[2]) * 0.5,
        Complex::new(-loads[2], loads[0]) * 0.5,
    ];
    let boundary = [vec![Complex::ONE; 2], s.to_vec()];
    let rows = vec![
        s.iter().map(|s| *s * *s * 2.0).collect(),
        vec![Complex::real(2.0); 2],
        s.iter().map(|s| *s * -2.0).collect(),
    ];
    Potentials::solve(s.to_vec(), &boundary, &traction, None, rows, mapping)
}

/// The moment problem: Ukadgaonker & Rao, *A general solution for moments
/// around holes in symmetric laminates*.
///
/// The rows are `m_x`, `m_y`, `m_xy`; only the last three components of
/// `loads` are read.
pub fn moment_potentials(
    d_matrix: &Matrix,
    loads: &[f64; 6],
    mapping: &Mapping,
) -> Result<Potentials, CutoutError> {
    let d = d_matrix;
    // (14), in ascending powers.
    let s = upper_half_pair([
        d[0][0],
        4.0 * d[0][2],
        2.0 * (d[0][1] + 2.0 * d[2][2]),
        4.0 * d[1][2],
        d[1][1],
    ])?;

    // (19), the paper's `p` and `q`: the moments of each potential.
    let moment = |i: usize, s: Complex| s * s * d[i][1] + s * (2.0 * d[i][2]) + d[i][0];
    let rows: Vec<Vec<Complex>> =
        (0..3).map(|i| s.iter().map(|s| moment(i, *s)).collect()).collect();

    // [2](61). The two halves of the twisting moment are only fixed up to a
    // constant, which the deflection decides.
    let boundary = [
        (0..2).map(|j| rows[0][j] / s[j]).collect::<Vec<_>>(),
        rows[1].clone(),
    ];
    let traction = [Complex::new(-loads[5], loads[3]), Complex::new(loads[4], -loads[5])];
    let free = [Complex::real(-0.5), Complex::new(0.0, 0.5)];
    Potentials::solve(s.to_vec(), &boundary, &traction, Some(&free), rows, mapping)
}
