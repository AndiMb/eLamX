//! What a criterion needs to know of a material.
//! Reference: `Criterion.getRequiredStrengths` in
//! eLamX2/Laminate/src/de/elamx/laminate/failure/Criterion.java and its overrides

use crate::failure::{FIBRE_FAILURE_ID, MAX_STRAIN_ID, TRESCA_ID, VON_MISES_ID};
use crate::model::Material;

/// Names of the strengths this criterion needs and the material does not have.
/// Without them a criterion divides by zero and reports nonsense.
pub fn missing(criterion: &str, m: &Material) -> Vec<String> {
    let all = [
        ("r_par_ten", m.r_par_ten),
        ("r_par_com", m.r_par_com),
        ("r_nor_ten", m.r_nor_ten),
        ("r_nor_com", m.r_nor_com),
        ("r_shear", m.r_shear),
    ];
    let needed = match criterion {
        MAX_STRAIN_ID => 0,
        VON_MISES_ID | TRESCA_ID => 1,
        FIBRE_FAILURE_ID => 2,
        _ => 5,
    };
    all[..needed].iter().filter(|(_, value)| !(*value > 0.0)).map(|(name, _)| name.to_string()).collect()
}
