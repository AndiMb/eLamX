//! Puck failure criterion - the application's default criterion for new plies.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/Puck.java

use super::{non_negative, BodyShape, Criterion, CriterionError, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};

pub const PSPD: &str = "puck.p_spd";
pub const PSPZ: &str = "puck.p_spz";
pub const A0: &str = "puck.a0";
pub const LAMBDA_MIN: &str = "puck.lambda_min";

pub struct Puck;

impl Criterion for Puck {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[PSPD, PSPZ, A0, LAMBDA_MIN]
    }

    fn evaluate(
        &self,
        material: &Material,
        &[p_spd, p_spz, a0, lambda_min]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        let afb = if s[0] >= 0.0 {
            s[0] / material.r_par_ten
        } else {
            -s[0] / material.r_par_com
        };

        let r_ass = fracture_resistance(material, p_spd)?;
        let p_ssd = p_spd * r_ass / material.r_shear;
        let d_temp = 1.0 + 2.0 * p_ssd;
        non_negative(d_temp, "Puck: shear strength tau_xyc")?;
        let tauxyc = material.r_shear * d_temp.sqrt();

        // Without transverse and shear stress there is no matrix exposure, and
        // the comparison at the end leaves the ply to its fibres.
        let mut azfb = 0.0_f64;
        let mut mode = "";
        if !(s[1] == 0.0 && s[2] == 0.0) {
            let b = 1.0 / material.r_shear / material.r_shear;
            if s[1] > 0.0 {
                // Mode A
                let mut a = (1.0 - p_spz * material.r_nor_ten / material.r_shear) / material.r_nor_ten;
                a *= a;
                let c = p_spz / material.r_shear;
                azfb = (a * s[1] * s[1] + b * s[2] * s[2]).sqrt() + c * s[1];
                mode = "MatrixFailureModusA";
            } else if (s[1] / s[2]).abs() <= r_ass / tauxyc.abs() {
                // Mode B
                let mut a = p_spd / material.r_shear;
                a *= a;
                let c = p_spd / material.r_shear;
                azfb = (a * s[1] * s[1] + b * s[2] * s[2]).sqrt() + c * s[1];
                mode = "MatrixFailureModusB";
            } else {
                // Mode C
                let a = 1.0 / material.r_nor_com / material.r_nor_com;
                let mut b = 0.5 / ((1.0 + p_ssd) * material.r_shear);
                b *= b;
                let c = -material.r_nor_com;
                azfb = (a * s[1] * s[1] + b * s[2] * s[2]) * c / s[1];
                mode = "MatrixFailureModusC";
            }
        }

        let rf_temp_min = if afb > azfb { 1.0 / afb } else { 1.0 / azfb };

        // Weakening of the fracture body near the fiber-failure envelope. There
        // is none with lambda_min = 1.
        if azfb != 0.0
            && lambda_min != 1.0
            && (rf_temp_min * s[0] > a0 * material.r_par_ten
                || rf_temp_min * s[0] < -a0 * material.r_par_com)
        {
            let d_temp = 1.0 - lambda_min * lambda_min;
            non_negative(d_temp, "Puck: weakening term (lambda_min)")?;
            let a = (1.0 - a0) / d_temp.sqrt();
            let delta = azfb / afb;

            let d_temp = 1.0 + delta * delta * (a * a - a0 * a0);
            non_negative(d_temp, "Puck: weakening term (lambda)")?;
            let lambda = (a0 + a * d_temp.sqrt()) / (1.0 + a * a * delta * delta) * delta;
            azfb /= lambda;
        }

        Ok(if afb > azfb {
            Verdict::fibre(
                1.0 / afb,
                if s[0] >= 0.0 { "FiberFailureTension" } else { "FiberFailureCompression" },
            )
        } else {
            Verdict::matrix(1.0 / azfb, mode)
        })
    }
}

/// The action plane's resistance to fracture from transverse shear.
fn fracture_resistance(material: &Material, p_spd: f64) -> Result<f64, CriterionError> {
    if p_spd == 0.0 {
        // The limit for a fracture curve without inclination.
        return Ok(0.5 * material.r_nor_com);
    }
    let d_temp = 1.0 + 2.0 * p_spd * material.r_nor_com / material.r_shear;
    non_negative(d_temp, "Puck: fracture resistance R_ASS")?;
    Ok(0.5 * material.r_shear / p_spd * (d_temp.sqrt() - 1.0))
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
        // Typical literature values for CFRP (Puck & Schürmann).
        m.additional_values = HashMap::from([
            (PSPD.to_string(), 0.3),
            (PSPZ.to_string(), 0.35),
            (A0.to_string(), 0.5),
            (LAMBDA_MIN.to_string(), 0.5),
        ]);
        m
    }

    /// Puck is not made for fabrics: with p R_nor_ten / R_shear above 1 the ply
    /// fails across the fibres before its strength. That is on the safe side,
    /// and existing projects calculate with it.
    #[test]
    fn a_fabric_fails_before_its_strength() {
        let mut m = material();
        (m.r_nor_ten, m.r_shear) = (580.0, 90.0);
        let slope = 0.35 * 580.0 / 90.0;
        let state = StressStrainState { stress: [0.0, 580.0, 0.0], strain: [0.0; 3] };
        let rf = Puck.reserve_factor(&m, None, &state).unwrap();
        assert_eq!(rf.note, None);
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0 / (2.0 * slope - 1.0), max_relative = 1e-12);
    }

    #[test]
    fn undamaged_at_zero_stress() {
        let state = StressStrainState {
            stress: [0.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Puck.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_tension_allowable() {
        let state = StressStrainState {
            stress: [2000.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Puck.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_type, FailureType::FiberFailure);
        assert_eq!(rf.failure_name, "FiberFailureTension");
    }

    #[test]
    fn reserve_factor_is_one_at_pure_fiber_compression_allowable() {
        let state = StressStrainState {
            stress: [-1200.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Puck.reserve_factor(&material(), None, &state).unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "FiberFailureCompression");
    }

    #[test]
    fn transverse_tension_triggers_mode_a_matrix_failure() {
        let state = StressStrainState {
            stress: [0.0, 20.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        let rf = Puck.reserve_factor(&material(), None, &state).unwrap();
        assert_eq!(rf.failure_type, FailureType::MatrixFailure);
        assert_eq!(rf.failure_name, "MatrixFailureModusA");
        assert!(rf.minimal_reserve_factor > 0.0 && rf.minimal_reserve_factor.is_finite());
    }

    #[test]
    fn missing_additional_value_is_an_error() {
        let material = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        let state = StressStrainState {
            stress: [100.0, 0.0, 0.0],
            strain: [0.0, 0.0, 0.0],
        };
        assert!(Puck.reserve_factor(&material, None, &state).is_err());
    }
}
