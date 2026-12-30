//! The two criteria Abaqus implements, as Abaqus implements them.
//! Reference: eLamX2/AdditionalAbaqusFailureCriteria/src/de/elamx/laminate/addFailureCriteriaAbaqus/{AbaqusTsaiWu,AbaqusAzziTsaiHill}.java
//!
//! Both have a namesake among the ordinary criteria, and neither agrees with
//! it. That is the point of having them: a laminate checked in eLamX and the
//! same laminate checked in a finite-element run should fail at the same load,
//! and it does not unless the check is the one the solver actually performs.
//! So these are not refinements of `tsai_wu` and `tsai_hill` - they are what
//! Abaqus does, differences included.
//!
//! The Tsai-Wu half lives in `solver_tsai_wu`, which Autodesk Helius shares
//! character for character.

use super::solver_tsai_wu::SolverTsaiWu;
use super::{missing_strengths, quadratic, BodyShape, Criterion, CriterionError, LayerContext, Parameters, ReserveFactorNote, Verdict};
use crate::model::{Material, StressStrainState};

pub const F12_STAR: &str = "abaqus_tsai_wu.f12_star";
/// The equibiaxial strength. Zero means "not measured", and then `F12_STAR` is
/// used instead - which is what the property sheet's default of 0 says.
pub const SIG_BIAX: &str = "abaqus_tsai_wu.sig_biax";

/// Abaqus's Tsai-Wu, which is [`SolverTsaiWu`] reading Abaqus's own two
/// parameters.
pub const ABAQUS_TSAI_WU: SolverTsaiWu = SolverTsaiWu { parameters: [F12_STAR, SIG_BIAX] };

pub struct AbaqusAzziTsaiHill;

impl Criterion for AbaqusAzziTsaiHill {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Edges
    }

    fn input_error(&self, material: &Material, _parameters: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
            .or_else(|| quadratic::open_tsai_hill(material, f64::abs))
    }

    fn evaluate(
        &self,
        material: &Material,
        _parameters: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        // `abs` on the cross term, which is Abaqus's own: the interaction
        // counts the same whichever way the product of the stresses points.
        Ok(quadratic::tsai_hill(material, state.stress, f64::abs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::{FailureType, ReserveFactorNote};
    use approx::assert_relative_eq;
    use std::collections::HashMap;

    fn material(sig_biax: f64) -> Material {
        let mut m = Material::new("m", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        m.r_par_ten = 2000.0;
        m.set_r_par_com(1200.0);
        m.r_nor_ten = 50.0;
        m.set_r_nor_com(150.0);
        m.set_r_shear(70.0);
        m.additional_values = HashMap::from([
            (F12_STAR.to_string(), -0.5),
            (SIG_BIAX.to_string(), sig_biax),
        ]);
        m
    }

    fn at(stress: [f64; 3]) -> StressStrainState {
        StressStrainState {
            stress,
            strain: [0.0, 0.0, 0.0],
        }
    }

    /// Every one of the three uniaxial allowables, each of which has to come
    /// out at exactly 1 - that is what an allowable is, and it holds whatever
    /// the interaction term does, because the interaction term drops out.
    #[test]
    fn azzi_tsai_hill_is_one_at_each_allowable() {
        for stress in [
            [2000.0, 0.0, 0.0],
            [-1200.0, 0.0, 0.0],
            [0.0, 50.0, 0.0],
            [0.0, -150.0, 0.0],
            [0.0, 0.0, 70.0],
            [0.0, 0.0, -70.0],
        ] {
            let rf = AbaqusAzziTsaiHill
                .reserve_factor(&material(0.0), None, &at(stress))
                .unwrap();
            assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
        }
    }

    /// The `abs` on the cross term, stated as what it does: swapping the sign
    /// of the transverse stress leaves the reserve factor alone, which an
    /// ordinary Azzi-Tsai-Hill would not.
    #[test]
    fn azzi_tsai_hill_ignores_the_sign_of_the_interaction() {
        let m = material(0.0);
        let with_tension = AbaqusAzziTsaiHill
            .reserve_factor(&m, None, &at([1000.0, 20.0, 0.0]))
            .unwrap();
        let mirrored = AbaqusAzziTsaiHill
            .reserve_factor(&m, None, &at([1000.0, -20.0, 0.0]))
            .unwrap();
        // Not equal outright: the transverse strength differs by sign too. What
        // is equal is the interaction's contribution, so the two agree once the
        // same transverse strength is used on both sides.
        let mut symmetric = material(0.0);
        symmetric.set_r_nor_com(50.0);
        let a = AbaqusAzziTsaiHill
            .reserve_factor(&symmetric, None, &at([1000.0, 20.0, 0.0]))
            .unwrap();
        let b = AbaqusAzziTsaiHill
            .reserve_factor(&symmetric, None, &at([1000.0, -20.0, 0.0]))
            .unwrap();
        assert_relative_eq!(a.minimal_reserve_factor, b.minimal_reserve_factor, epsilon = 1e-12);
        assert!(with_tension.minimal_reserve_factor != mirrored.minimal_reserve_factor);
    }

    #[test]
    fn undamaged_at_zero_stress() {
        for rf in [
            AbaqusAzziTsaiHill
                .reserve_factor(&material(0.0), None, &at([0.0; 3]))
                .unwrap(),
            ABAQUS_TSAI_WU
                .reserve_factor(&material(0.0), None, &at([0.0; 3]))
                .unwrap(),
        ] {
            assert_eq!(rf.failure_type, FailureType::Undamaged);
        }
    }

    /// Fibre tension, where the interaction term drops out of the Tsai-Wu
    /// quadratic and the answer is 1 for any `f12`.
    #[test]
    fn tsai_wu_is_one_at_the_fibre_tension_allowable() {
        for sig_biax in [0.0, 50.0] {
            let rf = ABAQUS_TSAI_WU
                .reserve_factor(&material(sig_biax), None, &at([2000.0, 0.0, 0.0]))
                .unwrap();
            assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
        }
    }

    /// Without an equibiaxial strength the criterion is the ordinary Tsai-Wu
    /// with the same `F12*`, so the two have to agree exactly.
    #[test]
    fn tsai_wu_without_a_biaxial_strength_is_the_ordinary_tsai_wu() {
        let mut m = material(0.0);
        m.additional_values
            .insert(super::super::F12_STAR.to_string(), -0.5);
        let state = at([800.0, -30.0, 25.0]);
        let abaqus = ABAQUS_TSAI_WU.reserve_factor(&m, None, &state).unwrap();
        let ordinary = super::super::TsaiWu.reserve_factor(&m, None, &state).unwrap();
        assert_eq!(abaqus.minimal_reserve_factor, ordinary.minimal_reserve_factor);
    }

    /// The equibiaxial strength is where the interaction term was calibrated,
    /// so the reserve factor is 1 there.
    #[test]
    fn the_biaxial_strength_is_on_the_failure_surface() {
        for sig_biax in [50.0, 50.5, 51.0] {
            let rf = ABAQUS_TSAI_WU
                .reserve_factor(&material(sig_biax), None, &at([sig_biax, sig_biax, 0.0]))
                .unwrap();
            assert_relative_eq!(rf.minimal_reserve_factor, 1.0, epsilon = 1e-12);
        }
    }

    /// No closed surface goes through 40 MPa here: |F12| would have to exceed
    /// sqrt(F11 F22). That is a wrong input, not a reserve factor.
    #[test]
    fn an_impossible_biaxial_strength_is_reported() {
        let rf = ABAQUS_TSAI_WU.reserve_factor(&material(40.0), None, &at([10.0, 10.0, 0.0])).unwrap();
        assert!(rf.minimal_reserve_factor.is_nan());
        assert_eq!(rf.note, Some(ReserveFactorNote::InvalidBiaxialStrength { value: 40.0 }));
    }
}
