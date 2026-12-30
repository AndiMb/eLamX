//! Hoffman failure criterion.
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/Hoffman.java

use super::{missing_strengths, quadratic, BodyShape, Criterion, CriterionError, LayerContext, Parameters, ReserveFactorNote, Verdict};
use crate::model::{Material, StressStrainState};

pub struct Hoffman;

impl Criterion for Hoffman {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Closer
    }

    fn input_error(&self, material: &Material, _parameters: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| quadratic::open_tensor(material, f12(material)))
    }

    fn evaluate(
        &self,
        material: &Material,
        _parameters: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        Ok(quadratic::evaluate(material, state.stress, f12(material)))
    }
}

/// Unlike Tsai-Wu/ZTL, Hoffman fixes F12 from the strengths directly rather
/// than taking an interaction-strength additional value.
fn f12(material: &Material) -> f64 {
    -1.0 / (2.0 * material.r_par_ten * material.r_par_com)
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
        let rf = Hoffman.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        // At s = [R_par_ten, 0, 0] the F12 cross-term vanishes (s1=0), so this
        // reduces to the same Q=x, L=1-x identity as Tsai-Wu: RF = 1.0.
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Hoffman.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
    }
}
