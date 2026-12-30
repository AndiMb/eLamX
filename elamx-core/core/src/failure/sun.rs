//! Sun failure criterion.
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/Sun.java

use super::{BodyShape, Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

pub struct Sun;

impl Criterion for Sun {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn evaluate(
        &self,
        material: &Material,
        _parameters: &Parameters,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        // A ply sandwiched between others has a higher in-situ transverse
        // tensile and shear strength than an edge/outer ply.
        let mut r_sp = material.r_shear;
        let mut r_sz = material.r_nor_ten;
        if context.is_some_and(|c| c.embedded) {
            r_sp *= 1.5;
            r_sz *= 1.5;
        }

        let fibre = if s[0] > 0.0 {
            Verdict::fibre(material.r_par_ten / s[0], "FibreFailureTension")
        } else {
            // `abs` rather than a minus sign: +infinity at s[0] == 0 too.
            Verdict::fibre((material.r_par_com / s[0]).abs(), "FibreFailureCompression")
        };
        let with_shear = |strength: f64| {
            (1.0 / ((s[1] / strength) * (s[1] / strength) + (s[2] / r_sp) * (s[2] / r_sp))).sqrt()
        };
        let matrix = if s[1] > 0.0 {
            Verdict::matrix(with_shear(r_sz), "MatrixFailureTension")
        } else {
            Verdict::matrix(with_shear(material.r_nor_com), "MatrixFailureCompression")
        };
        Ok(fibre.or_smaller(matrix))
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
        let rf = Sun.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Sun.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
    }

    #[test]
    fn embedded_layer_gets_a_higher_effective_transverse_strength() {
        // Non-embedded: RF = 1.0 exactly at the nominal R_nor_ten.
        let state_edge = StressStrainState {
            stress: [0.0, 50.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf_edge = Sun.reserve_factor(&material(), None, &state_edge).unwrap();
        assert_relative_eq!(rf_edge.minimal_reserve_factor, 1.0, epsilon = 1e-9);

        // Embedded: same nominal stress now only reaches 1/1.5 of the raised
        // effective strength, so the reserve factor should be 1.5.
        let embedded = LayerContext { angle_deg: 0.0, embedded: true, embedded_thickness: 0.0 };
        let rf_embedded = Sun
            .reserve_factor(&material(), Some(&embedded), &state_edge)
            .unwrap();
        assert_relative_eq!(rf_embedded.minimal_reserve_factor, 1.5, epsilon = 1e-9);
    }
}
