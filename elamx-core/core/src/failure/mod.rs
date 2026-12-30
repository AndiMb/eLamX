//! Failure criteria (Puck, Hashin, Tsai-Wu, ...) as Rust traits, replacing the
//! Java plugin hierarchy (`Criterion` abstract class + NetBeans `layer.xml`
//! registration) with a plain trait implemented by one type per criterion.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/{Criterion,ReserveFactor}.java,
//! eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/*.java
//!
//! The 3D failure envelope (`getAsMesh` in the Java original) lives in
//! `envelope`: the sampling is the criterion's own arithmetic and belongs
//! here, while turning the sampled grid into pixels is the frontend's job.
//! `body_mesh` gives the body to draw, with its edges in the mesh.
//! The FEA-specific criterion variants live beside the ordinary ones, one
//! module per solver: `abaqus`, `ansys`, `autodesk` and `ls_dyna`. They are not
//! refinements - they are what those solvers compute, and where a solver's
//! version of a criterion departs from the criterion, the departure is the
//! point.

mod abaqus;
mod ansys;
mod autodesk;
mod body_mesh;
mod christensen;
mod edge;
mod envelope;
mod fibre_failure;
mod fmc;
mod hashin;
mod hoffman;
mod laminate_envelope;
mod load_factor_search;
mod ls_dyna;
mod max_strain;
mod max_stress;
mod mayes;
mod metal;
mod puck;
mod quadratic;
mod reserve_factor;
mod rotem;
mod solver_hashin;
mod solver_tsai_wu;
mod sun;
mod tsai_hill;
mod tsai_wu;
mod ztl;

pub use abaqus::{
    AbaqusAzziTsaiHill, ABAQUS_TSAI_WU, F12_STAR as ABAQUS_F12_STAR, SIG_BIAX as ABAQUS_SIG_BIAX,
};
pub use ansys::{
    AnsysHashin, AnsysLarc03, LARC03_ALPHA_0 as ANSYS_LARC03_ALPHA_0, LARC03_G1C as ANSYS_LARC03_G1C,
    LARC03_G2C as ANSYS_LARC03_G2C,
};
pub use autodesk::{
    AutodeskHashin, ALPHA as AUTODESK_ALPHA, AUTODESK_TSAI_WU, F12_STAR as AUTODESK_F12_STAR,
    R23 as AUTODESK_R23, SIG_BIAX as AUTODESK_SIG_BIAX,
};
pub use body_mesh::{failure_body, BodyShape, FailureBody, Patch};
pub use christensen::Christensen;
pub use edge::Edge;
pub use envelope::{failure_envelope, FailureEnvelope, DEFAULT_QUALITY};
pub use fibre_failure::FibreFailure;
pub use fmc::{Fmc, M as FMC_M, MUE_SP as FMC_MUE_SP};
pub use hashin::Hashin;
pub use hoffman::Hoffman;
pub use laminate_envelope::{
    assemble_laminate_envelope, laminate_envelope, laminate_envelope_row_count, laminate_envelope_rows,
    laminate_rf_along, LaminateEnvelope, LaminateEnvelopeError,
    LaminateEnvelopeInput, LaminateEnvelopePoint, LaminateEnvelopeRay, LaminateFailureKind,
};
pub use ls_dyna::{
    LsDynaChangChang, LsDynaDaimlerCamanho, LsDynaDaimlerPinho, LsDynaTsaiWu,
    CAMANHO_G1C as LS_DYNA_CAMANHO_G1C, CAMANHO_G2C as LS_DYNA_CAMANHO_G2C,
    CHANG_CHANG_BETA as LS_DYNA_CHANG_CHANG_BETA, PINHO_ALPHA_0 as LS_DYNA_PINHO_ALPHA_0,
    TSAI_WU_BETA as LS_DYNA_TSAI_WU_BETA,
};
pub use max_strain::{MaxStrain, EPS_X, EPS_Y, GAMMA_XY, GLOBAL_LOCAL};
pub use max_stress::MaxStress;
pub use mayes::Mayes;
pub use metal::{is_isotropic, Tresca, VonMises};
pub use puck::{Puck, A0, LAMBDA_MIN, PSPD, PSPZ};
pub use reserve_factor::{FailureType, ReserveFactor, ReserveFactorNote, Strength, Verdict};
pub use rotem::{Rotem, EM as ROTEM_EM, RMC as ROTEM_RMC, RMT as ROTEM_RMT};
pub use sun::Sun;
pub use tsai_hill::TsaiHill;
pub use tsai_wu::{TsaiWu, F12_STAR};
pub use ztl::{Ztl, F12_STAR as ZTL_F12_STAR};

use crate::model::{Material, StressStrainState};
use std::collections::HashMap;

/// Minimal per-layer context a failure criterion may need beyond the material
/// and stress/strain state. Kept as an explicit, minimal struct rather than a
/// full `model::Layer` reference so this module doesn't need to depend on the
/// whole layer type - and because the embedding is a computed property of a
/// laminate's stacking order, not a field stored on `Layer`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerContext {
    /// Used by `MaxStrain`'s global/local strain option.
    pub angle_deg: f64,
    /// Whether the ply is sandwiched between others rather than sitting at a
    /// free surface. Used by `Sun` to raise the transverse tensile and the
    /// shear strength.
    pub embedded: bool,
    /// Thickness of the block of equal neighbouring plies this ply belongs to,
    /// 0 if the block reaches a free surface. Used by `AnsysLarc03` for its
    /// in-situ strengths.
    pub embedded_thickness: f64,
}

/// A criterion's material parameters, in the order of
/// [`Criterion::parameters`]; unused places are 0.
pub type Parameters = [f64; 4];

/// Up to this share of the ply's largest stress, a stress can be a rounding
/// error.
const ROUNDING: f64 = 1.0e-9;

/// A ply failure criterion.
///
/// Implementations provide [`evaluate`](Criterion::evaluate), the bare
/// formula. Callers use [`reserve_factor`](Criterion::reserve_factor), which
/// looks up the parameters and checks the material first - or, in a loop over
/// many states of one ply, do both once and then call
/// [`evaluate_stable`](Criterion::evaluate_stable).
pub trait Criterion {
    /// Keys of the additional material values the criterion reads.
    fn parameters(&self) -> &[&'static str] {
        &[]
    }

    /// The strengths the criterion reads. Without them there is no reserve
    /// factor.
    fn required_strengths(&self) -> &'static [Strength] {
        Strength::ALL
    }

    /// Why the criterion cannot answer for this material, if it cannot.
    fn input_error(&self, material: &Material, _parameters: &Parameters) -> Option<ReserveFactorNote> {
        missing_strengths(self.required_strengths(), material)
    }

    /// How the criterion's failure body is meshed.
    fn body_shape(&self) -> BodyShape {
        BodyShape::Grid
    }

    /// What a reader has to know about the criterion's answers for this
    /// material although it can give them.
    fn remark(&self, _material: &Material) -> Option<ReserveFactorNote> {
        None
    }

    /// The criterion's formula, for a material without
    /// [`input_error`](Criterion::input_error).
    fn evaluate(
        &self,
        material: &Material,
        parameters: &Parameters,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError>;

    /// Like [`evaluate`](Criterion::evaluate), but free of rounding noise. Many
    /// criteria have formulas of their own for tension and compression that do
    /// not meet at 0: where a normal stress is 0 or only a rounding error, both
    /// count and the smaller factor governs. Shear of that size is 0. As in
    /// eLamX's `Criterion.getStableReserveFactor`.
    fn evaluate_stable(
        &self,
        material: &Material,
        parameters: &Parameters,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<Verdict, CriterionError> {
        let at = |stress| self.evaluate(material, parameters, context, &StressStrainState { stress, strain: state.strain });
        let [parallel, normal, mut shear] = state.stress;
        let limit = ROUNDING * parallel.abs().max(normal.abs()).max(shear.abs());
        if shear.abs() <= limit {
            shear = 0.0;
        }
        let mut result = at([parallel, normal, shear])?;
        let (no_parallel, no_normal) = (parallel.abs() <= limit, normal.abs() <= limit);
        if !(limit > 0.0) || !(no_parallel || no_normal) {
            return Ok(result);
        }
        let below = |factor: f64, other: f64| factor >= 0.0 && factor < (1.0 - 1.0e-6) * other;
        for (sign_parallel, sign_normal) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            if (!no_parallel && sign_parallel < 0.0) || (!no_normal && sign_normal < 0.0) {
                continue;
            }
            let side = |small: f64| {
                at([
                    if no_parallel { sign_parallel * small } else { parallel },
                    if no_normal { sign_normal * small } else { normal },
                    shear,
                ])
            };
            let first = side(limit)?;
            if !below(first.factor, result.factor) {
                continue;
            }
            // Only the second value shows that it is the formula, and not the
            // size of the small stress.
            let second = side(1.0e-3 * limit)?;
            if below(second.factor, result.factor) && second.factor < 1.01 * first.factor {
                result = second;
            }
        }
        Ok(result)
    }

    /// Looks up the parameters in the material.
    fn resolve(&self, material: &Material) -> Result<Parameters, CriterionError> {
        let mut values = [0.0; 4];
        for (value, key) in values.iter_mut().zip(self.parameters()) {
            *value = additional_value(material, key)?;
        }
        Ok(values)
    }

    /// The governing reserve factor of a local stress/strain state. Where the
    /// material or the state does not allow one, the factor is NaN and the note
    /// says why.
    fn reserve_factor(
        &self,
        material: &Material,
        context: Option<&LayerContext>,
        state: &StressStrainState,
    ) -> Result<ReserveFactor, CriterionError> {
        checked(self, material, &[state], |parameters| {
            self.evaluate_stable(material, parameters, context, &without_negative_zero(state))
        })
    }

    /// Like [`reserve_factor`](Criterion::reserve_factor), but the factor
    /// refers to the variable part only: the smallest `lambda >= 0` at which
    /// `constant + lambda * variable` fails. 0 if the constant part fails by
    /// itself, infinite if no factor leads to failure.
    fn load_factor(
        &self,
        material: &Material,
        context: Option<&LayerContext>,
        constant: &StressStrainState,
        variable: &StressStrainState,
    ) -> Result<ReserveFactor, CriterionError> {
        checked(self, material, &[constant, variable], |parameters| {
            let constant = without_negative_zero(constant);
            load_factor_search::LoadFactorSearch::new(self, material, parameters, context, &constant, variable)
                .find()
        })
    }
}

/// A negative zero, for which `s >= 0` holds as well, becomes a positive one:
/// a strength divided by it would be a reserve factor below 0.
fn without_negative_zero(state: &StressStrainState) -> StressStrainState {
    StressStrainState { stress: state.stress.map(|s| s + 0.0), ..*state }
}

fn checked<C: Criterion + ?Sized>(
    criterion: &C,
    material: &Material,
    states: &[&StressStrainState],
    evaluate: impl FnOnce(&Parameters) -> Result<Verdict, CriterionError>,
) -> Result<ReserveFactor, CriterionError> {
    let parameters = criterion.resolve(material)?;
    if let Some(note) = criterion.input_error(material, &parameters) {
        return Ok(ReserveFactor::unknown(note));
    }
    if !states.iter().all(|state| is_finite(state)) {
        return Ok(ReserveFactor::unknown(ReserveFactorNote::Undefined));
    }
    match evaluate(&parameters) {
        Ok(verdict) if verdict.factor >= 0.0 => {
            Ok(ReserveFactor { note: criterion.remark(material), ..verdict.into() })
        }
        // NaN, a root of a negative number, or a negative factor: no load
        // factor is negative, whatever the formula says.
        _ => Ok(ReserveFactor::unknown(ReserveFactorNote::Undefined)),
    }
}

/// Whether a state is one at all. The laminate analysis has no stresses to
/// offer where the stiffness matrix is singular.
pub(crate) fn is_finite(state: &StressStrainState) -> bool {
    state.stress.iter().chain(&state.strain).all(|v| v.is_finite())
}

fn missing_strengths(required: &[Strength], material: &Material) -> Option<ReserveFactorNote> {
    // `!(x > 0)` rather than `x <= 0`, so that NaN counts as missing.
    let is_missing = |s: &Strength| !(s.of(material) > 0.0);
    // Asked first without collecting: it is the rule that nothing is missing.
    required.iter().any(is_missing).then(|| ReserveFactorNote::MissingStrengths {
        strengths: required.iter().copied().filter(is_missing).collect(),
    })
}

/// Whether the parameter a criterion calculates with is positive, or at least
/// not negative. NaN is neither.
fn invalid_parameter(key: &str, value: f64, zero_allowed: bool) -> Option<ReserveFactorNote> {
    let valid = value > 0.0 || (zero_allowed && value == 0.0);
    (!valid).then(|| ReserveFactorNote::InvalidParameter { key: key.to_string(), value, zero_allowed })
}

/// Decides between fibre and matrix failure where the shear stress enters both
/// conditions: under pure shear the factors are equal, and it is the matrix
/// that shear destroys.
fn fibre_or_matrix(fibre: Verdict, matrix: Verdict, shear: f64) -> Verdict {
    if matrix.factor < fibre.factor || (matrix.factor == fibre.factor && shear != 0.0) {
        matrix
    } else {
        fibre
    }
}

/// A named set of available failure criteria, replacing the Java original's
/// NetBeans `Lookup`-based plugin discovery (`Lookups.forPath("elamx/failurecriteria")`).
/// Each [`crate::model::Layer`]/`CltLayer` references a criterion by one of
/// these keys via its `criterion_id`.
pub type CriterionRegistry = HashMap<String, Box<dyn Criterion>>;

/// The criteria a ply is checked against, in order: `primary` first, then the
/// extra criteria, each id once. A repeated id adds nothing - the minimum over
/// a list cannot change by listing a member twice - so it is dropped rather
/// than evaluated again.
pub fn criterion_ids<'a>(primary: &'a str, extras: &'a [String]) -> Vec<&'a str> {
    let mut ids = Vec::with_capacity(1 + extras.len());
    ids.push(primary);
    for extra in extras {
        if !ids.contains(&extra.as_str()) {
            ids.push(extra.as_str());
        }
    }
    ids
}

/// Index of the smallest of `values`, a tie going to the EARLIER one: a later
/// value has to be strictly smaller to take over. That rule is what makes a
/// one-criterion list reproduce the single criterion bit for bit, and it
/// keeps the primary criterion - the one eLamX 3.x sees - governing whenever
/// an extra criterion merely agrees with it. `None` for an empty list.
///
/// NaN - a reserve factor that could not be determined - counts as smaller
/// than any number: it must not disappear behind a criterion that did answer.
pub fn governing_index(values: impl IntoIterator<Item = f64>) -> Option<usize> {
    let mut governing: Option<(usize, f64)> = None;
    for (index, value) in values.into_iter().enumerate() {
        if governing.is_none_or(|(_, best)| is_more_critical(value, best)) {
            governing = Some((index, value));
        }
    }
    governing.map(|(index, _)| index)
}

/// Whether a reserve factor takes over from `best`: strictly smaller, or the
/// first NaN.
pub fn is_more_critical(value: f64, best: f64) -> bool {
    value < best || (value.is_nan() && !best.is_nan())
}

/// Canonical id for [`Puck`] - the default criterion new layers fall back to
/// in the Java original (see `DataLayer`'s constructor).
pub const PUCK_ID: &str = "puck";
pub const MAX_STRESS_ID: &str = "max_stress";
pub const MAX_STRAIN_ID: &str = "max_strain";
pub const TSAI_HILL_ID: &str = "tsai_hill";
pub const TSAI_WU_ID: &str = "tsai_wu";
pub const HASHIN_ID: &str = "hashin";
pub const CHRISTENSEN_ID: &str = "christensen";
pub const EDGE_ID: &str = "edge";
pub const FIBRE_FAILURE_ID: &str = "fibre_failure";
pub const FMC_ID: &str = "fmc";
pub const HOFFMAN_ID: &str = "hoffman";
pub const MAYES_ID: &str = "mayes";
pub const ROTEM_ID: &str = "rotem";
pub const SUN_ID: &str = "sun";
pub const ZTL_ID: &str = "ztl";
pub const ABAQUS_TSAI_WU_ID: &str = "abaqus_tsai_wu";
pub const AUTODESK_TSAI_WU_ID: &str = "autodesk_tsai_wu";
pub const AUTODESK_HASHIN_ID: &str = "autodesk_hashin";
pub const LS_DYNA_CHANG_CHANG_ID: &str = "ls_dyna_chang_chang";
pub const LS_DYNA_TSAI_WU_ID: &str = "ls_dyna_tsai_wu";
pub const LS_DYNA_DAIMLER_CAMANHO_ID: &str = "ls_dyna_daimler_camanho";
pub const LS_DYNA_DAIMLER_PINHO_ID: &str = "ls_dyna_daimler_pinho";
pub const ANSYS_HASHIN_ID: &str = "ansys_hashin";
pub const ABAQUS_AZZI_TSAI_HILL_ID: &str = "abaqus_azzi_tsai_hill";
pub const VON_MISES_ID: &str = "von_mises";
pub const TRESCA_ID: &str = "tresca";

/// Registry containing the criteria implemented so far, keyed by their `*_ID` constants.
pub fn default_criterion_registry() -> CriterionRegistry {
    let mut registry: CriterionRegistry = HashMap::new();
    registry.insert(MAX_STRESS_ID.to_string(), Box::new(MaxStress));
    registry.insert(MAX_STRAIN_ID.to_string(), Box::new(MaxStrain));
    registry.insert(TSAI_HILL_ID.to_string(), Box::new(TsaiHill));
    registry.insert(TSAI_WU_ID.to_string(), Box::new(TsaiWu));
    registry.insert(HASHIN_ID.to_string(), Box::new(Hashin));
    registry.insert(PUCK_ID.to_string(), Box::new(Puck));
    registry.insert(CHRISTENSEN_ID.to_string(), Box::new(Christensen));
    registry.insert(EDGE_ID.to_string(), Box::new(Edge));
    registry.insert(FIBRE_FAILURE_ID.to_string(), Box::new(FibreFailure));
    registry.insert(FMC_ID.to_string(), Box::new(Fmc));
    registry.insert(HOFFMAN_ID.to_string(), Box::new(Hoffman));
    registry.insert(MAYES_ID.to_string(), Box::new(Mayes));
    registry.insert(ROTEM_ID.to_string(), Box::new(Rotem));
    registry.insert(SUN_ID.to_string(), Box::new(Sun));
    registry.insert(ZTL_ID.to_string(), Box::new(Ztl));
    // What the FE codes compute, for a laminate that is also going into a deck.
    registry.insert(ABAQUS_TSAI_WU_ID.to_string(), Box::new(ABAQUS_TSAI_WU));
    registry.insert(ABAQUS_AZZI_TSAI_HILL_ID.to_string(), Box::new(AbaqusAzziTsaiHill));
    registry.insert(AUTODESK_TSAI_WU_ID.to_string(), Box::new(AUTODESK_TSAI_WU));
    registry.insert(AUTODESK_HASHIN_ID.to_string(), Box::new(AutodeskHashin));
    registry.insert(LS_DYNA_CHANG_CHANG_ID.to_string(), Box::new(LsDynaChangChang));
    registry.insert(LS_DYNA_TSAI_WU_ID.to_string(), Box::new(LsDynaTsaiWu));
    registry.insert(LS_DYNA_DAIMLER_CAMANHO_ID.to_string(), Box::new(LsDynaDaimlerCamanho));
    registry.insert(LS_DYNA_DAIMLER_PINHO_ID.to_string(), Box::new(LsDynaDaimlerPinho));
    registry.insert(ANSYS_HASHIN_ID.to_string(), Box::new(AnsysHashin));
    // The two isotropic yield criteria, for a metal ply in a hybrid laminate.
    registry.insert(VON_MISES_ID.to_string(), Box::new(VonMises));
    registry.insert(TRESCA_ID.to_string(), Box::new(Tresca));
    registry
}

/// The value the Java original starts every criterion parameter at, keyed by
/// the same ids as [`Material::additional_values`].
///
/// In eLamX these live in each criterion module's `layer.xml`
/// (`elamx/additionalMaterialValues`), and `Material`'s constructor seeds every
/// freshly created material with them. This crate has no such registry - a
/// missing value is an error, so that a criterion never silently evaluates
/// against a parameter nobody chose (see [`additional_value`]).
///
/// The only such table: `web/src/lib/generated/defaultAdditionalValues.ts` is
/// written from it with the other bindings.
///
/// Reference: eLamX2/Laminate/src/de/elamx/laminate/layer.xml,
/// eLamX2/AdditionalFailureCriteria/src/de/elamx/laminate/addFailureCriteria/layer.xml
/// and eLamX2/AdditionalAbaqusFailureCriteria/src/de/elamx/laminate/addFailureCriteriaAbaqus/layer.xml.
pub const DEFAULT_ADDITIONAL_VALUES: &[(&str, f64)] = &[
    (PSPD, 0.3),
    (PSPZ, 0.35),
    (A0, 0.5),
    (LAMBDA_MIN, 0.5),
    (F12_STAR, -0.5),
    (ZTL_F12_STAR, -0.5),
    (EPS_X, 0.003),
    (EPS_Y, 0.003),
    (GAMMA_XY, 0.006),
    // A flag, not a strain: 0.3 is below the 0.5 threshold, i.e. "local".
    (GLOBAL_LOCAL, 0.3),
    (FMC_M, 3.1),
    (FMC_MUE_SP, 0.15),
    (ABAQUS_F12_STAR, -0.5),
    (AUTODESK_F12_STAR, -0.5),
    // The classical Hashin's own weighting, and a transverse-transverse shear
    // strength that is a plain number in the property sheet.
    (AUTODESK_ALPHA, 1.0),
    (AUTODESK_R23, 150.0),
    // Zero, and that means "no equibiaxial strength measured" rather than a
    // strength of nothing - see `abaqus::SIG_BIAX`.
    (ABAQUS_SIG_BIAX, 0.0),
    (AUTODESK_SIG_BIAX, 0.0),
    // LS-DYNA's own defaults: no shear in fibre tension, Camanho's two rates,
    // and the fracture plane at 53 degrees.
    (LS_DYNA_CHANG_CHANG_BETA, 0.0),
    (LS_DYNA_TSAI_WU_BETA, 0.0),
    (LS_DYNA_CAMANHO_G1C, 0.28),
    (LS_DYNA_CAMANHO_G2C, 0.79),
    (LS_DYNA_PINHO_ALPHA_0, 53.0),
    (ROTEM_EM, 4500.0),
    (ROTEM_RMC, 50.0),
    (ROTEM_RMT, 50.0),
    // Read by no registered criterion - see the note in `ansys` - but every
    // eLamX material carries them, so a material built from these defaults has
    // to come out of a save the way eLamX's would.
    (ANSYS_LARC03_G1C, 0.28),
    (ANSYS_LARC03_G2C, 0.79),
    (ANSYS_LARC03_ALPHA_0, 53.0),
];

/// [`DEFAULT_ADDITIONAL_VALUES`] as the map a [`Material`] carries.
pub fn default_additional_values() -> HashMap<String, f64> {
    DEFAULT_ADDITIONAL_VALUES
        .iter()
        .map(|(key, value)| ((*key).to_string(), *value))
        .collect()
}

/// A material is missing a value a criterion needs (e.g. Puck's `p_spd`), or
/// the criterion's equations produced a mathematically undefined result for
/// the given inputs (e.g. a negative value under a square root, which the
/// Java original raises as an `ArithmeticException`).
#[derive(Debug, Clone, PartialEq)]
pub struct CriterionError(pub String);

impl std::fmt::Display for CriterionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for CriterionError {}

/// Parameters that eLamX introduced after projects had been saved without
/// them. A file that lacks one gets the default, as in eLamX, instead of an
/// error.
const ADDED_LATER: &[&str] = &[ROTEM_EM, ROTEM_RMC, ROTEM_RMT];

fn additional_value(material: &Material, key: &str) -> Result<f64, CriterionError> {
    if let Some(value) = material.additional_values.get(key) {
        return Ok(*value);
    }
    if ADDED_LATER.contains(&key) {
        if let Some((_, value)) = DEFAULT_ADDITIONAL_VALUES.iter().find(|(name, _)| *name == key) {
            return Ok(*value);
        }
    }
    Err(CriterionError(format!(
        "material '{}' is missing the additional value '{key}'",
        material.id
    )))
}

fn non_negative(value: f64, context: &str) -> Result<(), CriterionError> {
    if value < 0.0 {
        Err(CriterionError(format!(
            "{context}: illegal negative value under a square root ({value})"
        )))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values are eLamX's, taken from its `layer.xml` files.
    #[test]
    fn the_defaults_are_those_of_elamx() {
        let java: HashMap<String, f64> = include_str!("../../tests/golden/java/additional_values.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| {
                let (name, value) = line.split_once(' ').unwrap();
                let key = crate::project::naming::additional_value_from_java(name).unwrap_or_else(|| panic!("{name}"));
                (key.to_string(), value.parse().unwrap())
            })
            .collect();
        assert_eq!(java.len(), 29);
        assert_eq!(default_additional_values(), java);
        assert_eq!(DEFAULT_ADDITIONAL_VALUES.len(), java.len(), "a key is listed twice");
    }

    /// Writes the table for the web app, beside the types ts-rs writes.
    #[cfg(feature = "ts")]
    #[test]
    fn export_default_additional_values() {
        let mut text = String::from(
            "// Written by `cargo test --features ts` from DEFAULT_ADDITIONAL_VALUES in\n\
             // elamx-core/core/src/failure/mod.rs. Do not edit this file manually.\n\n\
             /** What eLamX starts every parameter of a criterion at. */\n\
             export const DEFAULT_ADDITIONAL_VALUES: Record<string, number> = {\n",
        );
        for (key, value) in DEFAULT_ADDITIONAL_VALUES {
            text += &format!("  {key:?}: {value},\n");
        }
        text += "};\n";
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/src/lib/generated/defaultAdditionalValues.ts"), text).unwrap();
    }

    /// The point of the defaults is that a material carrying them can be
    /// evaluated by any criterion. Asserting the numbers themselves would only
    /// restate the table; asserting that no criterion reports a *missing*
    /// parameter is what the last-ply-failure analysis actually relies on.
    #[test]
    fn a_material_with_only_the_defaults_satisfies_every_criterion() {
        let mut material = Material::new("mat", "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        material.r_par_ten = 2000.0;
        material.r_par_com = 1200.0;
        material.r_nor_ten = 50.0;
        material.r_nor_com = 150.0;
        material.r_shear = 70.0;
        material.additional_values = default_additional_values();

        let state = StressStrainState {
            stress: [100.0, 20.0, 15.0],
            strain: [7.0e-4, 1.5e-3, 3.0e-3],
        };
        let context = LayerContext {
            angle_deg: 30.0,
            embedded: true,
            embedded_thickness: 0.0,
        };

        for (id, criterion) in default_criterion_registry() {
            let result = criterion.reserve_factor(&material, Some(&context), &state);
            if let Err(CriterionError(message)) = result {
                assert!(
                    !message.contains("missing the additional value"),
                    "criterion '{id}': {message}"
                );
            }
        }
    }

    #[test]
    fn criterion_ids_put_the_primary_first_and_drop_repeats() {
        let extras = vec!["hashin".to_string(), "puck".to_string(), "hashin".to_string(), "tsai_wu".to_string()];
        assert_eq!(criterion_ids("puck", &extras), vec!["puck", "hashin", "tsai_wu"]);
        assert_eq!(criterion_ids("puck", &[]), vec!["puck"]);
    }

    #[test]
    fn governing_index_takes_the_minimum_and_keeps_the_earlier_one_on_a_tie() {
        assert_eq!(governing_index([3.0, 1.5, 2.0]), Some(1));
        assert_eq!(governing_index([1.5, 1.5, 2.0]), Some(0));
        assert_eq!(governing_index([2.0, 1.5, 1.5]), Some(1));
        assert_eq!(governing_index([f64::INFINITY, f64::INFINITY]), Some(0));
        assert_eq!(governing_index([f64::INFINITY, 4.0]), Some(1));
        assert_eq!(governing_index(std::iter::empty()), None);
    }

    #[test]
    fn default_registry_contains_all_ported_criteria() {
        let registry = default_criterion_registry();
        for id in [
            MAX_STRESS_ID,
            MAX_STRAIN_ID,
            TSAI_HILL_ID,
            TSAI_WU_ID,
            HASHIN_ID,
            PUCK_ID,
            CHRISTENSEN_ID,
            EDGE_ID,
            FIBRE_FAILURE_ID,
            FMC_ID,
            HOFFMAN_ID,
            MAYES_ID,
            ROTEM_ID,
            SUN_ID,
            ZTL_ID,
            VON_MISES_ID,
            TRESCA_ID,
        ] {
            assert!(registry.contains_key(id), "missing criterion '{id}'");
        }
    }
}
