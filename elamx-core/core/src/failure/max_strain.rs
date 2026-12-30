//! Maximum strain criterion.
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/MaxStrain.java

use super::{invalid_parameter, missing_strengths, BodyShape, Criterion, CriterionError, LayerContext, Parameters, Strength, ReserveFactorNote, Verdict};
use crate::mathtools;
use crate::model::{Material, StressStrainState};

pub const EPS_X: &str = "max_strain.eps_x";
pub const EPS_Y: &str = "max_strain.eps_y";
pub const GAMMA_XY: &str = "max_strain.gamma_xy";
/// Threshold-encoded boolean (`> 0.5` means the strain limits above are
/// defined in the global rather than the local/fibre-aligned system),
/// matching the Java original's use of a `Double` additional value for this flag.
pub const GLOBAL_LOCAL: &str = "max_strain.global_local";

pub struct MaxStrain;

impl Criterion for MaxStrain {
    fn body_shape(&self) -> BodyShape {
        BodyShape::StrainBox
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[EPS_X, EPS_Y, GAMMA_XY, GLOBAL_LOCAL]
    }

    /// The criterion has strain limits of its own.
    fn required_strengths(&self) -> &'static [Strength] {
        &[]
    }

    fn input_error(&self, material: &Material, &[eps_x, eps_y, gamma_xy, _]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| invalid_parameter(EPS_X, eps_x, false))
            .or_else(|| invalid_parameter(EPS_Y, eps_y, false))
            .or_else(|| invalid_parameter(GAMMA_XY, gamma_xy, false))
    }

    fn evaluate(
        &self,
        _material: &Material,
        &[eps_x, eps_y, gamma_xy, global]: &Parameters,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let mut strains = state.strain;
        if strains == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        if let (true, Some(context)) = (global > 0.5, context) {
            let to_local = mathtools::strain_transform_glo_to_loc(context.angle_deg.to_radians());
            let to_global = mathtools::get_inverse(&to_local);
            let local = strains;
            for (strain, row) in strains.iter_mut().zip(&to_global) {
                *strain = row.iter().zip(&local).map(|(t, e)| t * e).sum();
            }
        }

        let governing = Verdict::fibre(eps_x / strains[0].abs(), "FiberFailure")
            .or_smaller(Verdict::matrix(eps_y / strains[1].abs(), "MatrixFailure"))
            .or_smaller(Verdict::matrix(gamma_xy / strains[2].abs(), "MatrixFailureShear"));
        Ok(if governing.factor == f64::INFINITY { Verdict { mode: "", ..governing } } else { governing })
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
        m.additional_values = HashMap::from([
            (EPS_X.to_string(), 0.015),
            (EPS_Y.to_string(), 0.005),
            (GAMMA_XY.to_string(), 0.02),
            (GLOBAL_LOCAL.to_string(), 0.0),
        ]);
        m
    }

    #[test]
    fn missing_additional_value_is_an_error() {
        let material = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        let state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.001, 0.0, 0.0],
        };
        assert!(MaxStrain.reserve_factor(&material, None, &state).is_err());
    }

    #[test]
    fn undamaged_at_zero_strain() {
        let state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = MaxStrain.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_the_allowable_strain_local() {
        let state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.015, 0.0, 0.0],
        };
        let rf = MaxStrain.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
    }

    #[test]
    fn global_flag_rotates_strain_through_layer_angle() {
        let mut mat = material();
        mat.additional_values
            .insert(GLOBAL_LOCAL.to_string(), 1.0);
        let context = LayerContext { angle_deg: 0.0, embedded: false, embedded_thickness: 0.0 };

        // At 0 degrees, global == local, so the result should match the local case.
        let local_state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.015, 0.0, 0.0],
        };
        let rf = MaxStrain
            .reserve_factor(&mat, Some(&context), &local_state)
            .unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
    }
}
