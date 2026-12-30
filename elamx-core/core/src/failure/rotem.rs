//! Rotem failure criterion.
//! Reference: eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/Rotem.java

use super::{invalid_parameter, missing_strengths, BodyShape, Criterion, CriterionError, LayerContext, Parameters, ReserveFactorNote, Verdict};
use crate::model::{Material, StressStrainState};

/// Young's modulus of the matrix alone.
pub const EM: &str = "rotem.em";
/// Compressive and tensile strength of the matrix alone.
pub const RMC: &str = "rotem.rmc";
pub const RMT: &str = "rotem.rmt";

pub struct Rotem;

impl Criterion for Rotem {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[EM, RMC, RMT]
    }

    fn input_error(&self, material: &Material, &[em, rmc, rmt, _]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| invalid_parameter(RMT, rmt, false))
            .or_else(|| invalid_parameter(RMC, rmc, false))
            .or_else(|| invalid_parameter(EM, em, true))
    }

    fn evaluate(
        &self,
        material: &Material,
        &[em, rmc, rmt, _]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        // No fibre failure without fibre stress.
        let fibre = if s[0] > 0.0 {
            Verdict::fibre(material.r_par_ten / s[0], "FibreFailureTension")
        } else if s[0] < 0.0 {
            Verdict::fibre(-material.r_par_com / s[0], "FibreFailureCompression")
        } else {
            Verdict::UNDAMAGED
        };
        let matrix = if s[1] >= 0.0 {
            Verdict::matrix(matrix_factor(material, s, material.r_nor_ten, em, rmt), "MatrixFailureTension")
        } else {
            Verdict::matrix(matrix_factor(material, s, material.r_nor_com, em, rmc), "MatrixFailureCompression")
        };
        if matrix.factor.is_nan() {
            return Ok(matrix);
        }
        Ok(fibre.or_smaller(matrix))
    }
}

/// Matrix failure after
/// `(E_m eps_1^2 / R_m)^2 + (sigma_2 / R_nor)^2 + (tau / R_shear)^2 = 1`.
/// The strain term grows with the fourth power of the load factor, so the
/// equation is a quadratic in the factor's square.
fn matrix_factor(material: &Material, s: [f64; 3], r_nor: f64, em: f64, rm: f64) -> f64 {
    let e = s[0] / material.e_par;
    let strain_part = em * e * e / rm;
    let q = strain_part * strain_part;
    let l = s[1] * s[1] / r_nor / r_nor + s[2] * s[2] / material.r_shear / material.r_shear;
    (2.0 / (l + (l * l + 4.0 * q).sqrt())).sqrt()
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
        let rf = Rotem.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        // The matrix strain term is far from its limit here.
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Rotem.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "FibreFailureTension");
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_compression_allowable() {
        let state = StressStrainState {
            stress: [-1200.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Rotem.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "FibreFailureCompression");
    }

    /// The matrix part reads the matrix's own stiffness and strength, and its
    /// factor is one in the sense of a load factor: applied, the condition is
    /// met exactly.
    #[test]
    fn the_matrix_factor_is_a_load_factor() {
        let mut m = material();
        m.additional_values.insert(EM.to_string(), 4000.0);
        m.additional_values.insert(RMC.to_string(), 1.0);
        m.additional_values.insert(RMT.to_string(), 0.5);
        for (stress, rm, r_nor) in [([900.0, 30.0, 20.0], 0.5, 50.0), ([900.0, -30.0, 20.0], 1.0, 150.0)] {
            let state = StressStrainState { stress, strain: [0.0; 3] };
            let rf = Rotem.reserve_factor(&m, None, &state).unwrap();
            assert_eq!(rf.failure_type, FailureType::MatrixFailure);
            let s = stress.map(|v| v * rf.minimal_reserve_factor);
            let strain: f64 = s[0] / 140000.0;
            let condition = (4000.0 * strain * strain / rm).powi(2) + (s[1] / r_nor).powi(2) + (s[2] / 70.0).powi(2);
            assert_relative_eq!(condition, 1.0, epsilon = 1e-12);
        }
    }
}
