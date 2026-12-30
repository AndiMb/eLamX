//! The Tsai-Wu that Abaqus and Autodesk Helius share, down to the last sign.
//! Reference: eLamX2/AdditionalAbaqusFailureCriteria/.../AbaqusTsaiWu.java and
//! eLamX2/AdditionalAutodeskFailureCriteria/.../AutodeskTsaiWu.java
//!
//! The two differ only in which material parameters they read - each solver's
//! criterion carries its own `f12star` and `sigbiax`, because a user
//! calibrating for one solver has no reason to have calibrated for the other.
//! That difference is real and is kept (the parameters travel separately
//! through the file); the arithmetic is not duplicated.

use super::{
    missing_strengths, quadratic, BodyShape, Criterion, CriterionError, LayerContext, Parameters, ReserveFactorNote,
    Verdict,
};
use crate::model::{Material, StressStrainState};

/// A solver's Tsai-Wu, told where to find its two parameters: `f12*`, then the
/// equibiaxial strength.
pub struct SolverTsaiWu {
    pub parameters: [&'static str; 2],
}

impl Criterion for SolverTsaiWu {
    fn body_shape(&self) -> BodyShape {
        BodyShape::Closer
    }

    fn parameters(&self) -> &[&'static str] {
        &self.parameters
    }

    fn input_error(&self, material: &Material, &[f12_star, sig_biax, ..]: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material).or_else(|| {
            if !(sig_biax > 0.0) {
                return quadratic::open_tensor(material, quadratic::normalized_f12(material, f12_star));
            }
            (!quadratic::is_biaxial_strength_possible(material, sig_biax))
                .then_some(ReserveFactorNote::InvalidBiaxialStrength { value: sig_biax })
        })
    }

    fn evaluate(
        &self,
        material: &Material,
        &[f12_star, sig_biax, ..]: &Parameters,
        _context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        // With an equibiaxial strength measured, the interaction term comes
        // from it rather than being a free parameter.
        let f12 = if sig_biax > 0.0 {
            quadratic::biaxial_f12(material, sig_biax)
        } else {
            quadratic::normalized_f12(material, f12_star)
        };
        Ok(quadratic::evaluate(material, state.stress, f12))
    }
}
