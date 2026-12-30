//! Tsai-Wu failure criterion.
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/TsaiWu.java

use super::{missing_strengths, quadratic, BodyShape, Criterion, CriterionError, LayerContext, Parameters, ReserveFactorNote, Verdict};
use crate::model::{Material, StressStrainState};

pub const F12_STAR: &str = "tsai_wu.f12_star";

pub struct TsaiWu;

impl Criterion for TsaiWu {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Closer
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[F12_STAR]
    }

    fn input_error(&self, material: &Material, &[f12_star, ..]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| quadratic::open_tensor(material, quadratic::normalized_f12(material, f12_star)))
    }

    fn evaluate(
        &self,
        material: &Material,
        &[f12_star, ..]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        Ok(quadratic::evaluate(material, state.stress, quadratic::normalized_f12(material, f12_star)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::FailureType;
    use approx::assert_relative_eq;
    use std::collections::HashMap;

    fn material() -> Material {
        let mut m = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 50.0;
        m.set_r_nor_com(150.0);
        m.set_r_shear(70.0);
        m.additional_values = HashMap::from([(F12_STAR.to_string(), -0.5)]);
        m
    }

    #[test]
    fn undamaged_at_zero_stress() {
        let state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = TsaiWu.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        // At s = [R_par_ten, 0, 0] the F12 cross-term vanishes, so the result
        // is independent of f12_star: RF = 1.0 algebraically for any strength
        // pair (verified analytically: Q = x, L = 1-x with x = Rt/Rc, giving
        // sqrt(L^2+4Q) = 1+x and RF = ((1+x)-(1-x))/(2x) = 1).
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = TsaiWu.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
    }

    #[test]
    fn missing_additional_value_is_an_error() {
        let material = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        let state = StressStrainState {
            stress: [100.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        assert!(TsaiWu.reserve_factor(&material, None, &state).is_err());
    }
}
