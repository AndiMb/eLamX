//! The four criteria LS-DYNA's composite material models use.
//! Reference: eLamX2/AdditionalLSDynaFailureCriteria/src/de/elamx/laminate/addFailureCriteriaLSDYNA/{LSDYNAChangChang,LSDYNATsaiWu,LSDYNADaimlerCamanho,LSDYNADaimlerPinho}.java
//!
//! MAT54's Chang-Chang and MAT55's Tsai-Wu share a fibre part and differ only
//! in how they treat the matrix; the two Daimler criteria are physically based
//! fracture-plane models, and the Pinho one searches that plane degree by
//! degree.

use super::{
    fibre_or_matrix, invalid_parameter, missing_strengths, quadratic, solver_hashin, BodyShape, Criterion, CriterionError,
    LayerContext, Parameters, ReserveFactorNote, Verdict,
};
use crate::model::{Material, StressStrainState};
use std::sync::LazyLock;

/// MAT54/MAT55's shear weighting in fibre tension: 1 is Hashin's full
/// interaction, 0 the pure maximum-stress check. The property sheet starts at
/// 0, which is LS-DYNA's own default.
pub const CHANG_CHANG_BETA: &str = "ls_dyna_chang_chang.beta";
pub const TSAI_WU_BETA: &str = "ls_dyna_tsai_wu.beta";
/// Camanho's two critical energy release rates. Only their RATIO enters, as
/// the weighting between the linear and the quadratic part of matrix tension.
pub const CAMANHO_G1C: &str = "ls_dyna_daimler_camanho.g1c";
pub const CAMANHO_G2C: &str = "ls_dyna_daimler_camanho.g2c";
/// The fracture-plane angle under pure transverse compression, in DEGREES. The
/// original rounds it UP to a whole degree before using it, so 52.1 is 53.
pub const PINHO_ALPHA_0: &str = "ls_dyna_daimler_pinho.alpha_0";

/// The fibre part MAT54 and MAT55 have in common. Tension is
/// `(sigma_1/R_t)^2 + beta (tau/S)^2 = 1`: Hashin's for beta = 1, the maximum
/// stress for beta = 0 (M. Osborne, University of Washington 2012, eq. 17).
fn fibre(material: &Material, s: [f64; 3], beta: f64) -> Verdict {
    if s[0] >= 0.0 {
        let q = s[0] * s[0] / material.r_par_ten / material.r_par_ten
            + beta * s[2] * s[2] / material.r_shear / material.r_shear;
        Verdict::fibre((1.0 / q).sqrt(), "FiberFailureTension")
    } else {
        Verdict::fibre(1.0 / (s[0].abs() / material.r_par_com), "FiberFailureCompression")
    }
}

/// MAT54.
pub struct LsDynaChangChang;

impl Criterion for LsDynaChangChang {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[CHANG_CHANG_BETA]
    }

    fn input_error(&self, material: &Material, &[beta, ..]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| invalid_parameter(CHANG_CHANG_BETA, beta, true))
    }

    fn evaluate(
        &self,
        material: &Material,
        &[beta, ..]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }
        // Transverse compression on the IN-PLANE shear strength, where
        // Hashin's mode C uses a transverse-transverse one. MAT54 has only
        // the one strength, so that is what it uses.
        let matrix = solver_hashin::matrix(material, s, material.r_shear, "LS-DYNA Chang-Chang")?;
        Ok(fibre_or_matrix(fibre(material, s, beta), matrix, s[2]))
    }
}

/// MAT55, which is MAT54's fibre part with one quadratic for the matrix
/// instead of two modes - it does not distinguish transverse tension from
/// transverse compression, only weights them differently.
pub struct LsDynaTsaiWu;

impl Criterion for LsDynaTsaiWu {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[TSAI_WU_BETA]
    }

    fn input_error(&self, material: &Material, &[beta, ..]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| invalid_parameter(TSAI_WU_BETA, beta, true))
    }

    fn evaluate(
        &self,
        material: &Material,
        &[beta, ..]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        let q = s[1] * s[1] / material.r_nor_ten / material.r_nor_com
            + s[2] * s[2] / material.r_shear / material.r_shear;
        let l = (material.r_nor_com - material.r_nor_ten) * s[1] / (material.r_nor_com * material.r_nor_ten);
        let matrix = Verdict::matrix(quadratic::smaller_root(q, l), "MatrixFailure");
        Ok(fibre_or_matrix(fibre(material, s, beta), matrix, s[2]))
    }
}

/// Daimler's Camanho, with the plane angle fixed at 53 degrees.
pub struct LsDynaDaimlerCamanho;

impl Criterion for LsDynaDaimlerCamanho {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[CAMANHO_G1C, CAMANHO_G2C]
    }

    fn input_error(&self, material: &Material, &[g1c, g2c, ..]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| no_kink_angle(material, camanho_eta_l(material)))
            .or_else(|| invalid_parameter(CAMANHO_G1C, g1c, true))
            .or_else(|| invalid_parameter(CAMANHO_G2C, g2c, false))
    }

    fn evaluate(
        &self,
        material: &Material,
        &[g1c, g2c, ..]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        let alpha0 = 53.0_f64.to_radians();
        let (sin0, cos0) = (alpha0.sin(), alpha0.cos());
        let r_l = material.r_shear;
        let r_t = material.r_nor_com * cos0 * (sin0 + cos0 / (2.0 * alpha0).tan());
        let eta_t = -1.0 / (2.0 * alpha0).tan();
        let eta_l = camanho_eta_l(material);

        let fibre = if s[0] > 0.0 {
            // The one registered criterion that reads the STRAIN beside
            // MaxStrain: the strength over the strain the material's own
            // modulus would need. Transverse contraction can shorten a fibre
            // in spite of a tensile stress, and then it does not fail.
            let strain = state.strain[0];
            let factor =
                if strain > 0.0 { material.r_par_ten / material.e_par.abs() / strain } else { f64::INFINITY };
            Verdict::fibre(factor, "FiberFailureTension")
        } else {
            // The kink band: the angle a fibre-compression failure rotates
            // into, and the stresses in it.
            let ratio = r_l / material.r_par_com;
            let phi_c = ((1.0 - (1.0 - 4.0 * (ratio + eta_l) * ratio).sqrt()) / (2.0 * (ratio + eta_l))).atan();
            let (sin, cos) = (phi_c.sin(), phi_c.cos());
            let sig_2m = sin * sin * s[0] + cos * cos * s[1] - 2.0 * sin * cos * s[2].abs();
            let tau_12m = (s[1] - s[0]) * sin * cos + s[2].abs() * (cos * cos - sin * sin);
            Verdict::fibre(friction_factor(r_l, tau_12m.abs() + eta_l * sig_2m), "FiberFailureCompression")
        };

        let matrix = if s[1] >= 0.0 {
            // Only the ratio of the two energy release rates enters.
            let g = g1c / g2c;
            let q = g * (s[1] / material.r_nor_ten) * (s[1] / material.r_nor_ten) + (s[2] / r_l) * (s[2] / r_l);
            let l = (1.0 - g) * s[1] / material.r_nor_ten;
            // The other form of the root, because g1c = 0 can make q zero.
            Verdict::matrix(2.0 / (l + (l * l + 4.0 * q).sqrt()), "MatrixFailureTension")
        } else {
            // Two planes are tried - the ply's own and the 53 degree one - and
            // the weaker wins.
            let own_plane = friction_factor(r_l, s[2].abs() + eta_l * s[1]);
            let theta = (-s[2].abs() / (s[1] * sin0)).atan();
            let tau_t = (-s[1] * cos0 * (sin0 - eta_t * cos0 * theta.cos())).max(0.0);
            let tau_l = (cos0 * (s[2].abs() + eta_l * s[1] * cos0 * theta.sin())).max(0.0);
            let q = tau_t / r_t * tau_t / r_t + tau_l / r_l * tau_l / r_l;
            let tilted_plane = 1.0 / q.sqrt();
            let factor = if tilted_plane <= own_plane { tilted_plane } else { own_plane };
            Verdict::matrix(factor, "MatrixFailureCompression")
        };
        Ok(fibre.or_smaller(matrix))
    }
}

/// The friction along the fibre in Camanho's criterion.
fn camanho_eta_l(material: &Material) -> f64 {
    let alpha0 = 53.0_f64.to_radians();
    let cos0 = alpha0.cos();
    -(material.r_shear * (2.0 * alpha0).cos()) / (material.r_nor_com * cos0 * cos0)
}

/// The kink angle follows from the ply failing at exactly its compressive
/// strength under pure fibre compression. That equation has no real solution
/// if the shear strength is too large in comparison, and the ply then seemed
/// to bear any compression.
fn no_kink_angle(material: &Material, eta_l: f64) -> Option<ReserveFactorNote> {
    let ratio = material.r_shear / material.r_par_com;
    let exists = 4.0 * (ratio + eta_l) * ratio <= 1.0;
    (!exists).then_some(ReserveFactorNote::NoKinkAngle)
}

/// Strength over effective shear, infinite where friction holds the plane shut.
fn friction_factor(strength: f64, effective_shear: f64) -> f64 {
    if effective_shear > 0.0 {
        strength / effective_shear
    } else {
        f64::INFINITY
    }
}

/// Cosine and sine of every whole degree of the half turn the plane is
/// searched over.
static PLANES: LazyLock<[(f64, f64); 180]> = LazyLock::new(|| {
    std::array::from_fn(|alpha| {
        let a = (alpha as f64).to_radians();
        (a.cos(), a.sin())
    })
});

/// Daimler's Pinho, which searches the fracture plane one whole degree at a
/// time over a half turn, and in fibre compression does so for a kink band
/// that rotates with the load.
pub struct LsDynaDaimlerPinho;

impl Criterion for LsDynaDaimlerPinho {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn parameters(&self) -> &'static [&'static str] {
        &[PINHO_ALPHA_0]
    }

    fn input_error(&self, material: &Material, &[alpha_0, ..]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material).or_else(|| {
            let whole = alpha_0.ceil();
            if !(whole > 0.0 && whole < 90.0) {
                return Some(ReserveFactorNote::InvalidFractureAngle { value: alpha_0 });
            }
            // r_t and eta_t as in `evaluate`, simplified.
            let alpha0 = whole.to_radians();
            let r_t = material.r_nor_com / (2.0 * alpha0.tan());
            no_kink_angle(material, -material.r_shear / (2.0 * alpha0).tan() / r_t)
        })
    }

    fn evaluate(
        &self,
        material: &Material,
        &[alpha_0, ..]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let s = state.stress;
        if s == [0.0; 3] {
            return Ok(Verdict::UNDAMAGED);
        }

        let alpha0 = alpha_0.ceil().to_radians();
        let plane = FracturePlane {
            r_t: material.r_nor_com
                * alpha0.cos()
                * (alpha0.sin() + alpha0.cos() / (2.0 * alpha0).tan()),
            eta_t: -1.0 / (2.0 * alpha0).tan(),
            material,
        };

        let matrix = Verdict::matrix(
            1.0 / plane.exposure(s[1], s[2]),
            if s[1] >= 0.0 { "MatrixFailureTension" } else { "MatrixFailureCompression" },
        );
        let fibre = if s[0] >= 0.0 {
            Verdict::fibre(material.r_par_ten / s[0], "FiberFailureTension")
        } else {
            Verdict::fibre(plane.kinking_factor(s, matrix.factor), "FiberFailureCompression")
        };
        Ok(if fibre.factor <= matrix.factor { fibre } else { matrix })
    }
}

/// The fracture-plane strengths and friction the Pinho criterion builds on.
struct FracturePlane<'a> {
    r_t: f64,
    eta_t: f64,
    material: &'a Material,
}

impl FracturePlane<'_> {
    /// Largest exposure of any plane under transverse stress and shear.
    fn exposure(&self, sig_2: f64, tau_12: f64) -> f64 {
        let r_l = self.material.r_shear;
        let mut max = 0.0_f64;
        for &(cos, sin) in PLANES.iter() {
            let sig_n = sig_2 * cos * cos;
            let tau_t = -sig_2 * sin * cos / self.r_t;
            let tau_l = tau_12 * cos / r_l;
            let shear = tau_t * tau_t + tau_l * tau_l;
            let exposure = if sig_n >= 0.0 {
                let normal = sig_n / self.material.r_nor_ten;
                (normal * normal + shear).sqrt()
            } else {
                shear.sqrt() + self.eta_t * sig_n / self.r_t
            };
            // Unlike `f64::max`, an undefined exposure is not passed over.
            if exposure > max || exposure.is_nan() {
                max = exposure;
            }
        }
        max
    }

    /// Fibre compression: the load factor at which the kink band, rotated by
    /// that same load, fails. Not a scaling of the present state, because the
    /// rotation grows with the load - so it is searched for, up to the matrix
    /// failure that would come first.
    fn kinking_factor(&self, s: [f64; 3], matrix_factor: f64) -> f64 {
        let material = self.material;
        let g = material.g;
        let ratio = material.r_shear / material.r_par_com;
        let eta_l = material.r_shear * self.eta_t / self.r_t;
        // The rotation under pure fibre compression, and the initial
        // misalignment it implies.
        let theta_c = ((1.0 - (1.0 - 4.0 * (ratio + eta_l) * ratio).sqrt()) / (2.0 * (ratio + eta_l))).atan();
        let theta_i = theta_c - theta_c * material.r_par_com / g;

        // From this load on the rotation grows without bound.
        let mut limit = matrix_factor;
        if s[0] < s[1] {
            let unbounded = g / (s[1] - s[0]) * (1.0 - 1.0e-9);
            if unbounded < limit {
                limit = unbounded;
            }
        }

        let excess = |factor: f64| factor * self.kink_band_exposure(s, factor, theta_i) - 1.0;
        const STEPS: i32 = 10;
        let (mut low, mut f_low) = (0.0, -1.0);
        let (mut high, mut f_high) = (0.0, -1.0);
        for i in 1..=STEPS {
            if !(f_high < 0.0) {
                break;
            }
            (low, f_low) = (high, f_high);
            high = limit * f64::from(i) / f64::from(STEPS);
            f_high = excess(high);
        }
        if !(f_high >= 0.0) {
            // Where the shear modulus sets the limit (after matrix failure,
            // say), the fibres buckle there without any more resistance.
            // Otherwise the matrix fails first.
            return if limit < matrix_factor { limit } else { f64::INFINITY };
        }

        // Illinois method.
        let mut side = 0;
        for _ in 0..100 {
            if !(high - low > 1.0e-13 * high) {
                break;
            }
            let x = (low * f_high - high * f_low) / (f_high - f_low);
            let f = excess(x);
            if f.abs() < 1.0e-14 {
                return x;
            }
            if f > 0.0 {
                (high, f_high) = (x, f);
                if side > 0 {
                    f_low *= 0.5;
                }
                side = 1;
            } else {
                (low, f_low) = (x, f);
                if side < 0 {
                    f_high *= 0.5;
                }
                side = -1;
            }
        }
        high
    }

    fn kink_band_exposure(&self, s: [f64; 3], factor: f64, theta_i: f64) -> f64 {
        let [sig_1, sig_2, tau] = s;
        // The band turns with the shear, whose sign therefore has no influence.
        let tau = tau.abs();
        let g = self.material.g;
        let theta = (theta_i * g + factor * tau) / (g + factor * (sig_1 - sig_2));
        let (sin, cos) = ((2.0 * theta).sin(), (2.0 * theta).cos());
        let sig_2m = (sig_1 + sig_2) / 2.0 - (sig_1 - sig_2) / 2.0 * cos - tau * sin;
        let tau_12m = -(sig_1 - sig_2) / 2.0 * sin + tau * cos;
        self.exposure(sig_2m, tau_12m)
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
        m.additional_values = HashMap::from([
            (CHANG_CHANG_BETA.to_string(), 0.0),
            (TSAI_WU_BETA.to_string(), 0.0),
            (CAMANHO_G1C.to_string(), 0.28),
            (CAMANHO_G2C.to_string(), 0.79),
            (PINHO_ALPHA_0.to_string(), 53.0),
        ]);
        m
    }

    fn at(stress: [f64; 3]) -> StressStrainState {
        StressStrainState {
            stress,
            strain: [0.0, 0.0, 0.0],
        }
    }

    /// With beta at zero, MAT54 and MAT55 agree with the plain stress ratios on
    /// the fibre allowables - which is the whole content of their fibre part
    /// there, and holds for both because they share it.
    #[test]
    fn the_fibre_allowables_come_out_at_one() {
        for criterion in [
            &LsDynaChangChang as &dyn Criterion,
            &LsDynaTsaiWu as &dyn Criterion,
        ] {
            for stress in [[2000.0, 0.0, 0.0], [-1200.0, 0.0, 0.0]] {
                let rf = criterion.reserve_factor(&material(), None, &at(stress)).unwrap();
                assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
                assert_eq!(rf.failure_type, FailureType::FiberFailure, "bei {stress:?}");
            }
        }
    }

    /// MAT54's two matrix modes at their own allowables. Transverse tension is
    /// the ordinary quadratic; transverse compression is built so that
    /// -R_nor_com comes out at one whatever the shear strength is.
    #[test]
    fn chang_changs_matrix_allowables_come_out_at_one() {
        for stress in [[0.0, 50.0, 0.0], [0.0, -150.0, 0.0], [0.0, 0.0, 70.0]] {
            let rf = LsDynaChangChang
                .reserve_factor(&material(), None, &at(stress))
                .unwrap();
            assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
        }
    }

    /// MAT55's single matrix quadratic, which has to pass through BOTH
    /// transverse allowables - that is what the linear term is for.
    #[test]
    fn the_matrix_quadratic_passes_through_both_transverse_allowables() {
        for stress in [[0.0, 50.0, 0.0], [0.0, -150.0, 0.0], [0.0, 0.0, 70.0]] {
            let rf = LsDynaTsaiWu
                .reserve_factor(&material(), None, &at(stress))
                .unwrap();
            assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
            assert_eq!(rf.failure_name, "MatrixFailure", "bei {stress:?}");
        }
    }

    /// Beta is the one parameter MAT54 and MAT55 take, and it only ever makes
    /// fibre tension worse: it adds the shear stress to that mode.
    #[test]
    fn beta_only_costs_reserve_in_fibre_tension() {
        let mut with_beta = material();
        with_beta.additional_values.insert(CHANG_CHANG_BETA.to_string(), 1.0);
        let state = at([1900.0, 0.0, 20.0]);
        let without = LsDynaChangChang
            .reserve_factor(&material(), None, &state)
            .unwrap();
        let with = LsDynaChangChang.reserve_factor(&with_beta, None, &state).unwrap();
        assert_relative_eq!(without.minimal_reserve_factor, 2000.0 / 1900.0, epsilon = 1e-12);
        assert!(with.minimal_reserve_factor < without.minimal_reserve_factor);
    }

    /// Pure transverse tension, where every fracture-plane model has to agree
    /// with the plain ratio: the governing plane is the ply's own, the shear on
    /// it is zero, and only the transverse strength is left.
    #[test]
    fn pinho_finds_the_obvious_plane_under_transverse_tension() {
        let rf = LsDynaDaimlerPinho
            .reserve_factor(&material(), None, &at([0.0, 25.0, 0.0]))
            .unwrap();
        assert_relative_eq!(rf.minimal_reserve_factor, 2.0, epsilon = 1e-9);
        assert_eq!(rf.failure_name, "MatrixFailureTension");
    }

    /// Camanho's fibre tension is a STRAIN check, so it has to scale with the
    /// strain and ignore the stress that comes with it.
    #[test]
    fn camanhos_fibre_tension_reads_the_strain() {
        let m = material();
        let state = StressStrainState {
            stress: [1000.0, 0.0, 0.0],
            strain: [0.005, 0.0, 0.0],
        };
        let rf = LsDynaDaimlerCamanho.reserve_factor(&m, None, &state).unwrap();
        assert_relative_eq!(
            rf.minimal_reserve_factor,
            2000.0 / 140000.0 / 0.005,
            epsilon = 1e-12
        );
        assert_eq!(rf.failure_name, "FiberFailureTension");
    }

    /// Only the RATIO of Camanho's two energy release rates enters, so scaling
    /// both by the same factor may not move the answer.
    #[test]
    fn only_the_ratio_of_the_release_rates_matters() {
        let mut scaled = material();
        scaled.additional_values.insert(CAMANHO_G1C.to_string(), 2.8);
        scaled.additional_values.insert(CAMANHO_G2C.to_string(), 7.9);
        let state = StressStrainState {
            stress: [0.0, 30.0, 15.0],
            strain: [0.0, 0.0, 0.0],
        };
        // Not bit for bit: 0.28/0.79 and 2.8/7.9 differ in the last place, and
        // the ratio is the only thing that reaches the answer.
        assert_relative_eq!(
            LsDynaDaimlerCamanho
                .reserve_factor(&material(), None, &state)
                .unwrap()
                .minimal_reserve_factor,
            LsDynaDaimlerCamanho
                .reserve_factor(&scaled, None, &state)
                .unwrap()
                .minimal_reserve_factor,
            epsilon = 1e-12
        );
    }

    /// The rounding of the plane angle, which is easy to miss and changes every
    /// number the criterion produces: 52.1 degrees is used as 53.
    #[test]
    fn pinho_rounds_the_plane_angle_up_to_a_whole_degree() {
        let state = at([0.0, -40.0, 20.0]);
        let mut rounded_up = material();
        rounded_up.additional_values.insert(PINHO_ALPHA_0.to_string(), 52.1);
        assert_eq!(
            LsDynaDaimlerPinho
                .reserve_factor(&rounded_up, None, &state)
                .unwrap()
                .minimal_reserve_factor,
            LsDynaDaimlerPinho
                .reserve_factor(&material(), None, &state)
                .unwrap()
                .minimal_reserve_factor
        );
    }

    #[test]
    fn undamaged_at_zero_stress() {
        for criterion in [
            &LsDynaChangChang as &dyn Criterion,
            &LsDynaTsaiWu as &dyn Criterion,
            &LsDynaDaimlerCamanho as &dyn Criterion,
            &LsDynaDaimlerPinho as &dyn Criterion,
        ] {
            let rf = criterion.reserve_factor(&material(), None, &at([0.0; 3])).unwrap();
            assert_eq!(rf.failure_type, FailureType::Undamaged);
        }
    }
}
