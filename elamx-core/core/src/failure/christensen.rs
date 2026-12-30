//! Christensen failure criterion (separate fiber and matrix quadratics).
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/Christensen.java

use super::{quadratic, BodyShape, Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

pub struct Christensen;

impl Criterion for Christensen {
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
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        let f1 = 1.0 / material.r_par_ten - 1.0 / material.r_par_com;
        let f2 = 1.0 / material.r_nor_ten - 1.0 / material.r_nor_com;
        let f11 = 1.0 / (material.r_par_ten * material.r_par_com);
        let f22 = 1.0 / (material.r_nor_ten * material.r_nor_com);
        let f66 = 1.0 / (material.r_shear * material.r_shear);

        let fibre = if s[0] == 0.0 {
            Verdict::UNDAMAGED
        } else {
            let q = f11 * s[0] * s[0];
            let l = f1 * s[0];
            Verdict::fibre(quadratic::smaller_root(q, l), "FiberFailure")
        };

        // Matrix failure (inter-fiber fracture). 0/0 without matrix stresses,
        // which the comparison leaves to the fibre.
        let q = f22 * s[1] * s[1] + f66 * s[2] * s[2];
        let l = f2 * s[1];
        Ok(fibre.or_smaller(Verdict::matrix(quadratic::smaller_root(q, l), "MatrixFailure")))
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
        let rf = Christensen.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Christensen.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
    }

    #[test]
    fn matrix_governs_when_fiber_stress_is_zero() {
        let state = StressStrainState {
            stress: [0.0, 50.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Christensen.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::MatrixFailure);
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
    }
}
