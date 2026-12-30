//! The Hashin that every module shares: eLamX's own, ANSYS's, and Autodesk
//! Helius's with its two extra parameters.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/HashinCriterion.java and
//! eLamX2/AdditionalAutodeskFailureCriteria/.../AutodeskHashin.java
//!
//! Four modes - fibre tension, fibre compression, matrix tension, matrix
//! compression - and the versions differ in exactly two numbers: how much of
//! the shear stress reaches fibre tension, and which shear strength the
//! matrix-compression mode is built on. Helius lets the user set both; the
//! other two fix the first at one and take the in-plane shear strength for the
//! second, having no other.

use super::{fibre_or_matrix, non_negative, CriterionError, Verdict};
use crate::model::Material;

pub(super) struct Weighting {
    pub alpha: f64,
    pub r23: f64,
}

pub(super) fn evaluate(
    material: &Material,
    s: [f64; 3],
    weighting: Weighting,
    context: &str,
) -> Result<Verdict, CriterionError> {
    if s == [0.0; 3] {
        return Ok(Verdict::UNDAMAGED);
    }

    let fibre = if s[0] >= 0.0 {
        let f = s[0] * s[0] / material.r_par_ten / material.r_par_ten
            + weighting.alpha * (s[2] * s[2] / material.r_shear / material.r_shear);
        Verdict::fibre((1.0 / f).sqrt(), "FiberFailureTension")
    } else {
        Verdict::fibre(1.0 / (s[0].abs() / material.r_par_com), "FiberFailureCompression")
    };
    Ok(fibre_or_matrix(fibre, matrix(material, s, weighting.r23, context)?, s[2]))
}

/// The two matrix modes, which LS-DYNA's Chang-Chang shares as well.
pub(super) fn matrix(material: &Material, s: [f64; 3], r23: f64, context: &str) -> Result<Verdict, CriterionError> {
    let shear = s[2] * s[2] / material.r_shear / material.r_shear;
    if s[1] >= 0.0 {
        let m = s[1] * s[1] / material.r_nor_ten / material.r_nor_ten + shear;
        return Ok(Verdict::matrix((1.0 / m).sqrt(), "MatrixFailureTension"));
    }
    let q = 0.25 * s[1] * s[1] / r23 / r23 + shear;
    let l = (0.25 * material.r_nor_com / r23 / r23 - 1.0 / material.r_nor_com) * s[1];
    let under_the_root = l * l + 4.0 * q;
    non_negative(under_the_root, context)?;
    Ok(Verdict::matrix((under_the_root.sqrt() - l) / (2.0 * q), "MatrixFailureCompression"))
}
