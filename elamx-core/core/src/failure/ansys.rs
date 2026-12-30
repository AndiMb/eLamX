//! What ANSYS offers for a composite ply.
//! Reference: eLamX2/AdditionalAnsysFailurecriteria/src/de/elamx/laminate/addFailureCriteriaAnsys/
//!
//! The module in the Java holds three criteria and REGISTERS ONE. Its
//! `layer.xml` has `AnsysHoffman` commented out as "ANSYS Vorzeichendefinition:
//! wahrscheinlich ueberfluessig" - it is the ordinary Hoffman - and
//! `AnsysLaRC03` as "funktioniert noch nicht". So eLamX offers neither, and
//! nor does [`super::default_criterion_registry`]. The LaRC03 is here all the
//! same, corrected as in 3.3 and compared with the original: offering it is
//! one line in the registry once somebody decides to.
//!
//! The LaRC03's three material parameters ARE registered, so every eLamX
//! material carries them and the file stores them.

use super::{quadratic, BodyShape, Criterion, CriterionError, Hashin, LayerContext, Parameters, Verdict};
use crate::model::{Material, StressStrainState};
use std::f64::consts::PI;

/// The LaRC03's two critical energy release rates and its fracture-plane angle
/// in degrees.
pub const LARC03_G1C: &str = "ansys_larc03.g1c";
pub const LARC03_G2C: &str = "ansys_larc03.g2c";
pub const LARC03_ALPHA_0: &str = "ansys_larc03.alpha_0";

/// ANSYS's Hashin is eLamX's: the classical weighting, and the in-plane shear
/// strength standing in for R23, the only one an ANSYS ply carries.
pub struct AnsysHashin;

impl Criterion for AnsysHashin {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn evaluate(
        &self,
        material: &Material,
        parameters: &Parameters,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        Hashin.evaluate(material, parameters, context, state)
    }
}

/// LaRC03 with in-situ strengths. Not registered - see the module note.
pub struct AnsysLarc03;

impl Criterion for AnsysLarc03 {
    fn parameters(&self) -> &'static [&'static str] {
        &[LARC03_G1C, LARC03_G2C, LARC03_ALPHA_0]
    }

    fn evaluate(
        &self,
        material: &Material,
        &[g1c, g2c, alpha_0, _]: &Parameters,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        // The fracture plane under pure transverse compression, rounded up to
        // a whole degree.
        let alpha_0 = alpha_0.ceil() as i32;
        let a0 = f64::from(alpha_0).to_radians();
        let r_l = material.r_shear;
        let r_t = material.r_nor_com * a0.cos() * (a0.sin() + a0.cos() / (2.0 * a0).tan());
        let eta_t = -1.0 / (2.0 * a0).tan();
        let eta_l = -(r_l * (2.0 * a0).cos()) / (material.r_nor_com * a0.cos() * a0.cos());

        let nue21 = material.nue21();
        let lam22 = 2.0 * (1.0 / material.e_nor - (nue21 * nue21) / material.e_par);
        let lam44 = 1.0 / material.g;

        // In-situ strengths: neighbouring equal plies act as one thicker ply,
        // and a block at a free surface has none.
        let thickness = context.map_or(0.0, |c| c.embedded_thickness);
        let thick_g =
            1.12 * 1.12 * lam22 / lam44 * (material.r_nor_ten / r_l) * (material.r_nor_ten / r_l);
        let (r_2is, r_lis, g) = if thickness >= 0.7 {
            (1.12 * 2.0_f64.sqrt() * material.r_nor_ten, 2.0_f64.sqrt() * r_l, thick_g)
        } else if thickness > 0.0 {
            (
                ((8.0 * g1c) / (PI * thickness * lam22)).sqrt(),
                ((8.0 * g2c) / (PI * thickness * lam44)).sqrt(),
                g1c / g2c,
            )
        } else {
            (material.r_nor_ten, r_l, thick_g)
        };

        // The kink band the fibres rotate into, and the stresses in it.
        let ratio = r_lis / material.r_par_com;
        let phi_c =
            ((1.0 - (1.0 - 4.0 * (ratio + eta_l) * ratio).sqrt()) / (2.0 * (ratio + eta_l))).atan();
        let phi = (s[2].abs() + (material.g - material.r_par_com) * phi_c) / (material.g + s[0] - s[1]);
        let (sin, cos) = (phi.sin(), phi.cos());
        let sig_2m = sin * sin * s[0] + cos * cos * s[1] - 2.0 * sin * cos * s[2];
        let tau_12m = -sin * cos * s[0] + sin * cos * s[1] + (cos * cos - sin * sin) * s[2];

        let tension = |sigma: f64, tau: f64| {
            let q = g * (sigma / r_2is) * (sigma / r_2is) + (tau / r_lis) * (tau / r_lis);
            let l = (1.0 - g) * sigma / r_2is;
            quadratic::smaller_root(q, l)
        };
        // Compression across the fibres: the worst plane between 0 and alpha_0.
        let compression = |sigma: f64, tau: f64| {
            let mut max = 0.0_f64;
            for alpha in 0..=alpha_0 {
                let a = f64::from(alpha).to_radians();
                let tau_t = (-sigma * a.cos() * (a.sin() - eta_t * a.cos())).max(0.0);
                let tau_l = (a.cos() * (tau.abs() + eta_l * sigma * a.cos())).max(0.0);
                max = max.max((tau_t / r_t) * (tau_t / r_t) + (tau_l / r_lis) * (tau_l / r_lis));
            }
            1.0 / max.sqrt()
        };

        let fibre = if s[0] >= 0.0 {
            // LaRC03 #3, a strain criterion.
            Verdict::fibre(material.r_par_ten / (material.e_par * state.strain[0].abs()), "FiberFailureTension")
        } else if sig_2m >= 0.0 {
            // LaRC03 #5
            Verdict::fibre(tension(sig_2m, tau_12m), "FiberFailureCompression")
        } else {
            // LaRC03 #4; 9999 is the original's "does not fail like this".
            let f = (tau_12m.abs() + eta_l * sig_2m) / r_lis;
            Verdict::fibre(if f > 0.0 { 1.0 / f } else { 9999.0 }, "FiberFailureCompression")
        };
        let matrix = if s[1] >= 0.0 {
            // LaRC03 #2
            Verdict::matrix(tension(s[1], s[2]), "MatrixFailureTension")
        } else if s[0] >= -material.r_nor_com {
            // LaRC03 #1
            Verdict::matrix(compression(s[1], s[2]), "MatrixFailureCompression")
        } else {
            // LaRC03 #6
            Verdict::matrix(compression(sig_2m, tau_12m), "MatrixFailureCompression")
        };
        Ok(fibre.or_smaller(matrix))
    }
}

#[cfg(test)]
mod tests {
    use super::super::FailureType;
    use super::*;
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

    fn at(stress: [f64; 3]) -> StressStrainState {
        StressStrainState {
            stress,
            strain: [0.0, 0.0, 0.0],
        }
    }

    /// ANSYS's Hashin is the classical one, so every uniaxial allowable is 1.
    #[test]
    fn the_allowables_come_out_at_one() {
        for stress in [
            [2000.0, 0.0, 0.0],
            [-1200.0, 0.0, 0.0],
            [0.0, 50.0, 0.0],
            [0.0, -150.0, 0.0],
            [0.0, 0.0, 70.0],
        ] {
            let rf = AnsysHashin.reserve_factor(&material(), None, &at(stress)).unwrap();
            assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
        }
    }

    /// It differs from Helius's by the two numbers Helius lets the user set:
    /// with alpha at one and R23 at the in-plane shear strength, they agree.
    #[test]
    fn it_is_helius_hashin_with_the_two_free_numbers_fixed() {
        use std::collections::HashMap;
        let mut m = material();
        m.additional_values = HashMap::from([
            (super::super::AUTODESK_ALPHA.to_string(), 1.0),
            (super::super::AUTODESK_R23.to_string(), m.r_shear),
        ]);
        let state = at([-800.0, -30.0, 25.0]);
        assert_eq!(
            AnsysHashin.reserve_factor(&m, None, &state).unwrap().minimal_reserve_factor,
            super::super::AutodeskHashin
                .reserve_factor(&m, None, &state)
                .unwrap()
                .minimal_reserve_factor
        );
    }

    #[test]
    fn undamaged_at_zero_stress() {
        let rf = AnsysHashin.reserve_factor(&material(), None, &at([0.0; 3])).unwrap();
        assert_eq!(rf.failure_type, FailureType::Undamaged);
    }
}
