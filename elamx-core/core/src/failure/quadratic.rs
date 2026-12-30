//! What the interactive criteria have in common: one quadratic equation in the
//! load factor (Tsai-Wu, Hoffman and the solvers' versions), and Tsai-Hill's
//! pure quadratic with strengths chosen by the sign of the stress.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/{QuadraticCriterion,TsaiHillCriterion}.java
//!
//! None of them can tell fibre from matrix failure, so all of them report
//! `GeneralMaterialFailure`.

use super::{ReserveFactorNote, Verdict};
use crate::model::Material;

/// The product term's coefficient from its normalised form `f12*`.
pub(super) fn normalized_f12(material: &Material, f12_star: f64) -> f64 {
    let f11 = 1.0 / (material.r_par_ten * material.r_par_com);
    let f22 = 1.0 / (material.r_nor_ten * material.r_nor_com);
    f12_star * (f11 * f22).sqrt()
}

/// The product term's coefficient from the equibiaxial strength: the
/// criterion comes out at exactly 1 for `sigma_1 = sigma_2 = sig_biax`.
pub(super) fn biaxial_f12(material: &Material, sig_biax: f64) -> f64 {
    let f1 = 1.0 / material.r_par_ten - 1.0 / material.r_par_com;
    let f2 = 1.0 / material.r_nor_ten - 1.0 / material.r_nor_com;
    let f11 = 1.0 / (material.r_par_ten * material.r_par_com);
    let f22 = 1.0 / (material.r_nor_ten * material.r_nor_com);
    (1.0 - (f1 + f2) * sig_biax - (f11 + f22) * sig_biax * sig_biax) / (2.0 * sig_biax * sig_biax)
}

/// Whether `f11 s1^2 + 2 f12 s1 s2 + f22 s2^2` is positive for all stresses.
pub(super) fn open_surface(f11: f64, f22: f64, f12: f64) -> Option<ReserveFactorNote> {
    let closed = f12 * f12 < f11 * f22;
    (!closed).then_some(ReserveFactorNote::OpenSurface)
}

/// [`open_surface`] for the Tsai-Wu tensor.
pub(super) fn open_tensor(material: &Material, f12: f64) -> Option<ReserveFactorNote> {
    let f11 = 1.0 / (material.r_par_ten * material.r_par_com);
    let f22 = 1.0 / (material.r_nor_ten * material.r_nor_com);
    open_surface(f11, f22, f12)
}

/// [`open_surface`] for Tsai-Hill, whose strengths change with the quadrant.
/// Only a negative product term can cancel the others.
pub(super) fn open_tsai_hill(material: &Material, interaction: impl Fn(f64) -> f64) -> Option<ReserveFactorNote> {
    for (sign, r_par) in [(-1.0, material.r_par_com), (1.0, material.r_par_ten)] {
        for (other_sign, r_nor) in [(-1.0, material.r_nor_com), (1.0, material.r_nor_ten)] {
            let f12 = -1.0 / (2.0 * r_par * r_par);
            if f12 * interaction(sign * other_sign) < 0.0 {
                if let Some(note) = open_surface(1.0 / (r_par * r_par), 1.0 / (r_nor * r_nor), f12) {
                    return Some(note);
                }
            }
        }
    }
    None
}

/// Whether a closed failure surface passes through this equibiaxial strength.
pub(super) fn is_biaxial_strength_possible(material: &Material, sig_biax: f64) -> bool {
    biaxial_f12(material, sig_biax).abs() < normalized_f12(material, 1.0)
}

/// The load factor from `q rf^2 + l rf = 1`. NaN where that has no positive
/// solution, instead of the negative one: a load turned round is not this load.
pub(super) fn smaller_root(q: f64, l: f64) -> f64 {
    let root = ((l * l + 4.0 * q).sqrt() - l) / (2.0 * q);
    if root >= 0.0 {
        root
    } else {
        f64::NAN
    }
}

/// Solves `Q rf^2 + L rf = 1` for the Tsai-Wu tensor with this `f12`.
pub(super) fn evaluate(material: &Material, s: [f64; 3], f12: f64) -> Verdict {
    let f1 = 1.0 / material.r_par_ten - 1.0 / material.r_par_com;
    let f2 = 1.0 / material.r_nor_ten - 1.0 / material.r_nor_com;
    let f11 = 1.0 / (material.r_par_ten * material.r_par_com);
    let f22 = 1.0 / (material.r_nor_ten * material.r_nor_com);
    let f66 = 1.0 / (material.r_shear * material.r_shear);

    let q = f11 * s[0] * s[0] + 2.0 * f12 * s[0] * s[1] + f22 * s[1] * s[1] + f66 * s[2] * s[2];
    let l = f1 * s[0] + f2 * s[1];
    if q == 0.0 && l == 0.0 {
        return Verdict::UNDAMAGED;
    }
    Verdict::general(smaller_root(q, l))
}

/// Tsai-Hill. `interaction` turns `sigma_1 * sigma_2` into the product the
/// criterion uses - Abaqus takes its absolute value.
pub(super) fn tsai_hill(material: &Material, s: [f64; 3], interaction: impl Fn(f64) -> f64) -> Verdict {
    let r_par = if s[0] > 0.0 { material.r_par_ten } else { material.r_par_com };
    let r_nor = if s[1] > 0.0 { material.r_nor_ten } else { material.r_nor_com };
    let f11 = 1.0 / (r_par * r_par);
    let f12 = -1.0 / (2.0 * r_par * r_par);
    let f22 = 1.0 / (r_nor * r_nor);
    let f66 = 1.0 / (material.r_shear * material.r_shear);

    let q = f11 * s[0] * s[0] + 2.0 * f12 * interaction(s[0] * s[1]) + f22 * s[1] * s[1] + f66 * s[2] * s[2];
    if q == 0.0 {
        return Verdict::UNDAMAGED;
    }
    Verdict::general(1.0 / q.sqrt())
}
