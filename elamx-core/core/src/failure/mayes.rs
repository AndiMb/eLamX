//! Mayes failure criterion.
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/Mayes.java

use super::{fibre_or_matrix, BodyShape, Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

pub struct Mayes;

impl Criterion for Mayes {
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

        let with_shear = |stress: f64, strength: f64| {
            (1.0 / (stress * stress / strength / strength + s[2] * s[2] / material.r_shear / material.r_shear)).sqrt()
        };
        let fibre = if s[0] > 0.0 {
            Verdict::fibre(with_shear(s[0], material.r_par_ten), "FibreFailureTension")
        } else {
            Verdict::fibre(with_shear(s[0], material.r_par_com), "FibreFailureCompression")
        };
        let matrix = if s[1] >= 0.0 {
            Verdict::matrix(with_shear(s[1], material.r_nor_ten), "MatrixFailureTension")
        } else {
            Verdict::matrix(with_shear(s[1], material.r_nor_com), "MatrixFailureCompression")
        };
        Ok(fibre_or_matrix(fibre, matrix, s[2]))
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
        let rf = Mayes.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Mayes.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "FibreFailureTension");
    }

    #[test]
    fn matrix_tension_governs_when_smaller_than_fiber_reserve() {
        let state = StressStrainState {
            stress: [10.0, 50.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Mayes.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::MatrixFailure);
    }
}
