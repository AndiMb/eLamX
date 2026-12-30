//! Hashin failure criterion, in eLamX's own form and in ANSYS's.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/HashinCriterion.java,
//! eLamX2/AdditionalFailureCriteria/.../Hashin.java and
//! eLamX2/AdditionalAnsysFailurecriteria/.../AnsysHashin.java
//!
//! The original derives both from one base class since 3.3, because they are
//! the same criterion; here they are one type registered twice.

use super::solver_hashin::{self, Weighting};
use super::{BodyShape, Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

pub struct Hashin;

impl Criterion for Hashin {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn evaluate(
        &self,
        material: &Material,
        _parameters: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        // The classical weighting of the shear stress, and the in-plane shear
        // strength standing in for the transverse one.
        let weighting = Weighting { alpha: 1.0, r23: material.r_shear };
        solver_hashin::evaluate(material, state.stress, weighting, "Hashin")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::FailureType;
    use approx::assert_relative_eq;

    fn material() -> Material {
        let mut m = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 50.0;
        m.set_r_nor_com(150.0);
        m.set_r_shear(70.0);
        m
    }

    #[test]
    fn undamaged_at_zero_stress() {
        let state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Hashin.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Hashin.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_compression_allowable() {
        let state = StressStrainState {
            stress: [-1200.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Hashin.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
    }

    #[test]
    fn matrix_tension_governs_when_smaller_than_fiber_reserve() {
        let state = StressStrainState {
            stress: [10.0, 50.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Hashin.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::MatrixFailure);
    }
}
