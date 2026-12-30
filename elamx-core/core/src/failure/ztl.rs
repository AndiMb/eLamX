//! ZTL failure criterion (Tsai-Wu-style matrix quadratic plus a separate,
//! possibly-governing fiber check).
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/ZTL.java

use super::{missing_strengths, quadratic, BodyShape, Criterion, CriterionError, LayerContext, Parameters, ReserveFactorNote, Verdict};
use crate::model::{Material, StressStrainState};

pub const F12_STAR: &str = "ztl.f12_star";

pub struct Ztl;

impl Criterion for Ztl {
    fn body_shape(&self) -> BodyShape {
        BodyShape::CutEllipsoid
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
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        let f12 = quadratic::normalized_f12(material, f12_star);
        let matrix = Verdict::matrix(quadratic::evaluate(material, s, f12).factor, "MatrixFailure");
        let fibre = if s[0] >= 0.0 {
            Verdict::fibre(material.r_par_ten / s[0], "FiberFailureTension")
        } else {
            Verdict::fibre(-material.r_par_com / s[0], "FiberFailureCompression")
        };
        // Under pure fibre stress both factors are equal up to rounding, and it
        // is the fibre that fails.
        Ok(if fibre.factor <= matrix.factor * (1.0 + 1.0e-12) { fibre } else { matrix })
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
        let rf = Ztl.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn fibre_wins_the_tie_at_pure_fiber_tension_allowable() {
        // At s0 = R_par_ten (s1=s2=0) both the matrix quadratic and the direct
        // fiber check evaluate to 1.0. Nothing but the fibre is loaded.
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Ztl.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
    }

    #[test]
    fn missing_additional_value_is_an_error() {
        let material = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        let state = StressStrainState {
            stress: [100.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        assert!(Ztl.reserve_factor(&material, None, &state).is_err());
    }
}
