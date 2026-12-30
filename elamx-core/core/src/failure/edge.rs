//! Edge failure criterion (seven independent half-plane/quadric checks; the
//! smallest applicable reserve factor governs).
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/Edge.java

use super::{BodyShape, Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

pub struct Edge;

impl Criterion for Edge {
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

        let r_pz = material.r_par_ten;
        let r_pd = material.r_par_com;
        let r_sz = material.r_nor_ten;
        let r_sd = material.r_nor_com;
        let r_sp = material.r_shear;

        // In the original's order, a later check needing a strictly smaller
        // factor to take over.
        let mut governing = Verdict::UNDAMAGED;
        if s[1] > 0.0 {
            // 1. RF1 * sigma2 = R_sz
            governing = governing.or_smaller(Verdict::matrix(r_sz / s[1], "MatrixFailureTension"));
            // 2. RF2^2*(sigma2/R_sz)^2 + RF2^2*(tau12/R_sp)^2 = 1
            let rf2 = (1.0 / ((s[1] / r_sz) * (s[1] / r_sz) + (s[2] / r_sp) * (s[2] / r_sp))).sqrt();
            governing = governing.or_smaller(Verdict::matrix(rf2, "MatrixShearFailure"));
        }
        if s[1] < 0.0 {
            // 3. RF3 * sigma2 = -R_sd
            governing = governing.or_smaller(Verdict::matrix(-r_sd / s[1], "MatrixFailureCompression"));
        }
        if s[0] > 0.0 {
            // 4. RF4 * sigma1 = R_pz
            governing = governing.or_smaller(Verdict::fibre(r_pz / s[0], "FibreFailureTension"));
        }
        if s[0] < 0.0 {
            // 5. RF5 * sigma1 = -R_pd
            governing = governing.or_smaller(Verdict::fibre(-r_pd / s[0], "FibreFailureCompression"));
        }
        // 6. RF6 * |tau12| = R_sp
        governing = governing.or_smaller(Verdict::matrix(r_sp / s[2].abs(), "ShearFailure"));
        if s[0] < 0.0 && s[2] != 0.0 {
            // 7. Fibre compression and shear together.
            let rf7 = 1.0 / ((-s[0] / r_pd) + (s[2].abs() / r_sp));
            governing = governing.or_smaller(Verdict::fibre(rf7, "FibreShearFailure"));
        }
        Ok(governing)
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
        let rf = Edge.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Edge.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "FibreFailureTension");
    }

    #[test]
    fn combined_fibre_shear_interaction_can_govern() {
        // s0 = -R_pd (RF5 alone would be 1.0), plus a modest shear stress.
        // RF7 = 1/(1 + |s2|/R_sp) < 1.0 and beats both RF5 and RF6 here.
        let state = StressStrainState {
            stress: [-1200.0, 0.0, 7.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Edge.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0 / 1.1, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "FibreShearFailure");
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
    }
}
