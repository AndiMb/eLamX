//! Translation between the Java class names an `.elamx` file stores and the
//! ids this crate uses.
//!
//! The file format identifies failure criteria, bending-stiffness idealisations
//! and material parameters by fully qualified Java class name, because that is
//! how the NetBeans `Lookup` registry addressed them. This crate uses short
//! stable ids instead. Every such pairing lives here rather than being spread
//! across the reader and the writer, so the two directions cannot drift apart -
//! `round_trip_every_mapping` in the tests below enforces that.
//!
//! Reference: eLamX2/File_Support/src/de/elamx/filesupport/,
//! eLamX2/Classical_Laminated_Plate_Theory_UI/.../buckling/LoadSaveLaminateHookImpl.java

use crate::failure;
use crate::micromechanics::Model;
use crate::plate::{Ansatz, BoundaryCondition, DMatrixKind};

/// Classes eLamX has renamed: `(name in the file, name today)`.
///
/// It keeps WRITING the old one, so that older versions read new files, and
/// reads both (`SavedClass` there, 0fac04c).
const ALIASES: &[(&str, &str)] = &[(
    "de.elamx.clt.optimization.MinimalReserveFactorImplementation",
    "de.elamx.clt.reservefactor.MinimalReserveFactorImplementation",
)];

/// The name a class has in the file, whichever of its names is given.
fn saved_name(java: &str) -> &str {
    ALIASES.iter().find(|(_, today)| *today == java).map_or(java, |(saved, _)| *saved)
}

pub(super) const MATERIAL: &str = "de.elamx.laminate.DefaultMaterial";
pub(super) const MICRO_MATERIAL: &str = "de.elamx.micromechanics.MicroMechanicMaterial";

/// Whether a `<material>` is of one of the two kinds this crate knows.
pub fn is_material_class(java: &str) -> bool {
    [MATERIAL, MICRO_MATERIAL].contains(&java)
}

/// Shape functions of a plate, by the name of the Java enum constant.
const ANSATZ: [(Ansatz, &str); 2] = [(Ansatz::Beam, "BEAM"), (Ansatz::Legendre, "LEGENDRE")];

pub fn ansatz_from_java(java: &str) -> Option<Ansatz> {
    ANSATZ.iter().find(|(_, j)| *j == java).map(|(a, _)| *a)
}

pub fn ansatz_to_java(ansatz: Ansatz) -> &'static str {
    ANSATZ.iter().find(|(a, _)| *a == ansatz).map_or("BEAM", |(_, j)| *j)
}

/// Failure criteria: `(core id, Java class name)`.
///
/// A criterion eLamX cannot resolve falls back to Puck *silently* when the
/// original reads a file (see `LaminateLoadSaveImpl`). This crate reports the
/// unknown name instead - a laminate quietly evaluated against the wrong
/// criterion is worse than a refused file.
const CRITERIA: &[(&str, &str)] = &[
    (failure::PUCK_ID, "de.elamx.laminate.failure.Puck"),
    (failure::MAX_STRESS_ID, "de.elamx.laminate.addFailureCriteria.MaxStress"),
    (failure::MAX_STRAIN_ID, "de.elamx.laminate.addFailureCriteria.MaxStrain"),
    (failure::TSAI_HILL_ID, "de.elamx.laminate.addFailureCriteria.TsaiHill"),
    (failure::TSAI_WU_ID, "de.elamx.laminate.addFailureCriteria.TsaiWu"),
    (failure::HASHIN_ID, "de.elamx.laminate.addFailureCriteria.Hashin"),
    (failure::CHRISTENSEN_ID, "de.elamx.laminate.addFailureCriteria.Christensen"),
    (failure::EDGE_ID, "de.elamx.laminate.addFailureCriteria.Edge"),
    (failure::FIBRE_FAILURE_ID, "de.elamx.laminate.addFailureCriteria.FibreFailure"),
    (failure::FMC_ID, "de.elamx.laminate.addFailureCriteria.FMC"),
    (failure::HOFFMAN_ID, "de.elamx.laminate.addFailureCriteria.Hoffman"),
    (failure::MAYES_ID, "de.elamx.laminate.addFailureCriteria.Mayes"),
    (failure::ROTEM_ID, "de.elamx.laminate.addFailureCriteria.Rotem"),
    (failure::SUN_ID, "de.elamx.laminate.addFailureCriteria.Sun"),
    (failure::ZTL_ID, "de.elamx.laminate.addFailureCriteria.ZTL"),
    // One module per solver, and one package per module.
    (failure::ABAQUS_TSAI_WU_ID, "de.elamx.laminate.addFailureCriteriaAbaqus.AbaqusTsaiWu"),
    (
        failure::ABAQUS_AZZI_TSAI_HILL_ID,
        "de.elamx.laminate.addFailureCriteriaAbaqus.AbaqusAzziTsaiHill",
    ),
    (failure::AUTODESK_TSAI_WU_ID, "de.elamx.laminate.addFailureCriteriaAutodesk.AutodeskTsaiWu"),
    (failure::AUTODESK_HASHIN_ID, "de.elamx.laminate.addFailureCriteriaAutodesk.AutodeskHashin"),
    (failure::LS_DYNA_CHANG_CHANG_ID, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNAChangChang"),
    (failure::LS_DYNA_TSAI_WU_ID, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNATsaiWu"),
    (failure::LS_DYNA_DAIMLER_CAMANHO_ID, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNADaimlerCamanho"),
    (failure::LS_DYNA_DAIMLER_PINHO_ID, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNADaimlerPinho"),
    (failure::ANSYS_HASHIN_ID, "de.elamx.laminate.addFailureCriteriaAnsys.AnsysHashin"),
    // The two isotropic ones come from their own module, hence the package.
    (failure::VON_MISES_ID, "de.elamx.laminate.addFailureCriteriaMetal.vonMises"),
    (failure::TRESCA_ID, "de.elamx.laminate.addFailureCriteriaMetal.Tresca"),
];

/// Extra per-material values: `(core key, Java tag name)`.
///
/// Only the parameters the ported criteria actually read are listed. Anything
/// else in the file is
/// preserved verbatim under its Java name (see `Material::additional_values`),
/// so writing a file back does not silently drop what this crate cannot use.
const ADDITIONAL_VALUES: &[(&str, &str)] = &[
    (failure::PSPD, "de.elamx.laminate.failure.Puck.pspd"),
    (failure::PSPZ, "de.elamx.laminate.failure.Puck.pspz"),
    (failure::A0, "de.elamx.laminate.failure.Puck.a0"),
    (failure::LAMBDA_MIN, "de.elamx.laminate.failure.Puck.lambda_min"),
    (failure::F12_STAR, "de.elamx.laminate.addFailureCriteria.TsaiWu.f12star"),
    (failure::ZTL_F12_STAR, "de.elamx.laminate.addFailureCriteria.ZTL.f12star"),
    (failure::EPS_X, "de.elamx.laminate.addFailureCriteria.MaxStrain.eps_x"),
    (failure::EPS_Y, "de.elamx.laminate.addFailureCriteria.MaxStrain.eps_y"),
    (failure::GAMMA_XY, "de.elamx.laminate.addFailureCriteria.MaxStrain.gamma_xy"),
    (failure::GLOBAL_LOCAL, "de.elamx.laminate.addFailureCriteria.MaxStrain.global_lokal"),
    (failure::ROTEM_EM, "de.elamx.laminate.addFailureCriteria.Rotem.em"),
    (failure::ROTEM_RMC, "de.elamx.laminate.addFailureCriteria.Rotem.rmc"),
    (failure::ROTEM_RMT, "de.elamx.laminate.addFailureCriteria.Rotem.rmt"),
    (failure::FMC_M, "de.elamx.laminate.addFailureCriteria.FMC.m"),
    (failure::FMC_MUE_SP, "de.elamx.laminate.addFailureCriteria.FMC.muesp"),
    (
        failure::ABAQUS_F12_STAR,
        "de.elamx.laminate.addFailureCriteriaAbaqus.AbaqusTsaiWu.f12star",
    ),
    (
        failure::ABAQUS_SIG_BIAX,
        "de.elamx.laminate.addFailureCriteriaAbaqus.AbaqusTsaiWu.sigbiax",
    ),
    (
        failure::AUTODESK_F12_STAR,
        "de.elamx.laminate.addFailureCriteriaAutodesk.AutodeskTsaiWu.f12star",
    ),
    (
        failure::AUTODESK_SIG_BIAX,
        "de.elamx.laminate.addFailureCriteriaAutodesk.AutodeskTsaiWu.sigbiax",
    ),
    // The Java names this one `alp`, and the tag is what the file has.
    (failure::AUTODESK_ALPHA, "de.elamx.laminate.addFailureCriteriaAutodesk.AutodeskHashin.alp"),
    (failure::AUTODESK_R23, "de.elamx.laminate.addFailureCriteriaAutodesk.AutodeskHashin.R23"),
    (failure::LS_DYNA_CHANG_CHANG_BETA, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNAChangChang.beta"),
    (failure::LS_DYNA_TSAI_WU_BETA, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNATsaiWu.beta"),
    (failure::LS_DYNA_CAMANHO_G1C, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNADaimlerCamanho.g1c"),
    (failure::LS_DYNA_CAMANHO_G2C, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNADaimlerCamanho.g2c"),
    (failure::LS_DYNA_PINHO_ALPHA_0, "de.elamx.laminate.addFailureCriteriaLSDYNA.LSDYNADaimlerPinho.alp0"),
    (failure::ANSYS_LARC03_G1C, "de.elamx.laminate.addFailureCriteriaAnsys.AnsysLaRC03.g1c"),
    (failure::ANSYS_LARC03_G2C, "de.elamx.laminate.addFailureCriteriaAnsys.AnsysLaRC03.g2c"),
    (failure::ANSYS_LARC03_ALPHA_0, "de.elamx.laminate.addFailureCriteriaAnsys.AnsysLaRC03.alp0"),
    (crate::model::R13, "de.elamx.laminate.Interlaminar.r13"),
    (crate::model::R23, "de.elamx.laminate.Interlaminar.r23"),
    (crate::model::R33T, "de.elamx.laminate.Interlaminar.r33t"),
];

/// Bending-stiffness idealisations: `(kind, Java class name)`. Same silent
/// fallback in the original, same refusal here.
const D_MATRIX: &[(DMatrixKind, &str)] = &[
    (DMatrixKind::Standard, "de.elamx.clt.plate.dmatrix.StandardDMatrixServiceImpl"),
    (DMatrixKind::SpecialOrthotropic, "de.elamx.clt.plate.dmatrix.SpecialOrthotropicDMatrixServiceImpl"),
    (DMatrixKind::DTilde, "de.elamx.clt.plate.dmatrix.DtildeDMatrixServiceImpl"),
];

/// Micromechanical models: `(model, Java class name)`.
///
/// Two packages, because the rule of mixtures and the manual-input dummy ship
/// with the program while the other six come from the separately deployed
/// `AdditionalMicroMechanicModels`. eLamX's reader falls back to the rule of
/// mixtures for a name it cannot resolve - silently, and for each of the four
/// stored model choices independently; this crate reports the name instead.
const MICRO_MODELS: &[(Model, &str)] = &[
    (Model::Manual, "de.elamx.micromechanics.models.ManualInputDummyModel"),
    (Model::RuleOfMixture, "de.elamx.micromechanics.models.Mischungsregel_m"),
    (Model::Abolinsh, "de.elamx.micromechanics.addmicromechanicmodels.Abolinsh"),
    (Model::Chamis, "de.elamx.micromechanics.addmicromechanicmodels.Chamis"),
    (Model::HalpinTsai, "de.elamx.micromechanics.addmicromechanicmodels.HalpinTsai"),
    (Model::HopkinsChamis, "de.elamx.micromechanics.addmicromechanicmodels.HopkinsChamis"),
    (Model::Puck, "de.elamx.micromechanics.addmicromechanicmodels.Puck"),
    (Model::Hsb3710202, "de.elamx.micromechanics.addmicromechanicmodels.HSB3710202"),
];

/// Stiffener profiles: `(profile code, Java class name)`.
///
/// Note where the classes live: the direct input is part of the plate UI
/// module, the two profiles come from the separately deployed
/// `AdditionalStiffeners`. A file written by an eLamX without that module
/// installed can therefore only carry the direct input - and a file that names
/// a profile eLamX cannot resolve loses that stiffener *silently*
/// (`LoadSaveStiffeners.load` just skips it). This crate refuses instead, for
/// the reason the module header gives.
const STIFFENER_PROFILES: &[(&str, &str)] = &[
    ("direct", "de.elamx.clt.plateui.stiffenerui.DefaultStiffenerProperties"),
    ("i_profile", "de.elamx.clt.plate.AdditionalStiffeners.I_StiffenerProperties"),
    ("t_profile", "de.elamx.clt.plate.AdditionalStiffeners.T_StiffenerProperties"),
];

/// Spring-in models: `(model code, Java class name)`. The enhanced model is
/// the one that ships in `AdditionalSpringInModels`, which is why the two
/// packages differ.
const SPRING_IN_MODELS: &[(&str, &str)] = &[
    ("simple_radford", "de.elamx.clt.springin.SimpleRadfordSpringInModel"),
    (
        "enhanced_radford",
        "de.elamx.clt.springin.additionalmodels.EnhancedRadfordSpringInModel",
    ),
];

/// Cutout shapes: `(shape code, Java class name)`. Only the circle ships with
/// the cutout module itself; the other three come from
/// `AdditionalCutoutGeometries`, which is why the packages differ.
const CUTOUT_SHAPES: &[(&str, &str)] = &[
    ("circular", "de.elamx.clt.cutout.CircularCutoutGeometry"),
    (
        "elliptical",
        "de.elamx.clt.plate.AdditionalCutoutGeometries.EllipticalCutoutGeometry",
    ),
    (
        "square",
        "de.elamx.clt.plate.AdditionalCutoutGeometries.SquareCutoutGeometry",
    ),
    (
        "rectangular",
        "de.elamx.clt.plate.AdditionalCutoutGeometries.RectangularCutoutGeometry",
    ),
];

/// Optimisers: `(code, Java class name)`. The first two ship with the
/// optimisation module, the other two with `AdditionalOptimizers`.
const OPTIMIZERS: &[(&str, &str)] = &[
    ("sequential", "de.elamx.clt.optimization.sda.SequentialDecisionApproach"),
    ("genetic", "de.elamx.clt.optimization.hauffe.HauffeOptimizer"),
    (
        "exhaustive",
        "de.elamx.clt.optimization.additionaloptimizers.branchandbound.BranchAndBoundOptimizer",
    ),
    (
        "todoroki",
        "de.elamx.clt.optimization.additionaloptimizers.todoroki.TodorokiOptimizer",
    ),
];

/// Optimisation constraints: `(kind, Java class name)`. Each lives in the
/// module whose analysis it wraps, which is why two of them are called the
/// same thing in different packages.
const CONSTRAINTS: &[(&str, &str)] = &[
    ("clt", "de.elamx.clt.optimization.MinimalReserveFactorImplementation"),
    ("buckling", "de.elamx.clt.plate.MinimalBucklingReserveFactorImpl"),
    ("deformation", "de.elamx.clt.plate.MinimalDeformationReserveFactorImpl"),
    (
        "pressure_vessel",
        "de.elamx.clt.pressurevessel.optimization.MinimalReserveFactorImplementation",
    ),
    ("tube", "de.elamx.clt.pressurevessel.optimization.TubeReserveFactorImplementation"),
];

/// Edge conditions are stored as the index into eLamX's own `boundary_cond`
/// array (`plateui/buckling/InputPanel`), so the ORDER here is the file format.
const BOUNDARY: [BoundaryCondition; 6] = [
    BoundaryCondition::SimplySimply,
    BoundaryCondition::ClampedClamped,
    BoundaryCondition::ClampedFree,
    BoundaryCondition::FreeFree,
    BoundaryCondition::SimplyClamped,
    BoundaryCondition::SimplyFree,
];

pub fn criterion_from_java(java: &str) -> Option<&'static str> {
    CRITERIA.iter().find(|(_, j)| *j == java).map(|(id, _)| *id)
}

pub fn criterion_to_java(id: &str) -> Option<&'static str> {
    CRITERIA.iter().find(|(i, _)| *i == id).map(|(_, j)| *j)
}

pub fn additional_value_from_java(java: &str) -> Option<&'static str> {
    ADDITIONAL_VALUES.iter().find(|(_, j)| *j == java).map(|(k, _)| *k)
}

pub fn additional_value_to_java(key: &str) -> Option<&'static str> {
    ADDITIONAL_VALUES.iter().find(|(k, _)| *k == key).map(|(_, j)| *j)
}

pub fn d_matrix_from_java(java: &str) -> Option<DMatrixKind> {
    D_MATRIX.iter().find(|(_, j)| *j == java).map(|(k, _)| *k)
}

pub fn d_matrix_to_java(kind: DMatrixKind) -> &'static str {
    D_MATRIX
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, j)| *j)
        .expect("every DMatrixKind has a Java class name")
}

pub fn micro_model_from_java(java: &str) -> Option<Model> {
    MICRO_MODELS.iter().find(|(_, j)| *j == java).map(|(m, _)| *m)
}

pub fn micro_model_to_java(model: Model) -> &'static str {
    MICRO_MODELS
        .iter()
        .find(|(m, _)| *m == model)
        .map(|(_, j)| *j)
        .expect("every micromechanical model has a Java class name")
}

pub fn stiffener_profile_from_java(java: &str) -> Option<&'static str> {
    STIFFENER_PROFILES.iter().find(|(_, j)| *j == java).map(|(c, _)| *c)
}

pub fn stiffener_profile_to_java(code: &str) -> Option<&'static str> {
    STIFFENER_PROFILES.iter().find(|(c, _)| *c == code).map(|(_, j)| *j)
}

pub fn spring_in_model_from_java(java: &str) -> Option<&'static str> {
    SPRING_IN_MODELS.iter().find(|(_, j)| *j == java).map(|(c, _)| *c)
}

pub fn spring_in_model_to_java(code: &str) -> Option<&'static str> {
    SPRING_IN_MODELS.iter().find(|(c, _)| *c == code).map(|(_, j)| *j)
}

pub fn cutout_shape_from_java(java: &str) -> Option<&'static str> {
    CUTOUT_SHAPES.iter().find(|(_, j)| *j == java).map(|(c, _)| *c)
}

pub fn cutout_shape_to_java(code: &str) -> Option<&'static str> {
    CUTOUT_SHAPES.iter().find(|(c, _)| *c == code).map(|(_, j)| *j)
}

pub fn optimizer_from_java(java: &str) -> Option<&'static str> {
    OPTIMIZERS.iter().find(|(_, j)| *j == java).map(|(c, _)| *c)
}

pub fn optimizer_to_java(code: &str) -> Option<&'static str> {
    OPTIMIZERS.iter().find(|(c, _)| *c == code).map(|(_, j)| *j)
}

pub fn constraint_from_java(java: &str) -> Option<&'static str> {
    let java = saved_name(java);
    CONSTRAINTS.iter().find(|(_, j)| *j == java).map(|(c, _)| *c)
}

pub fn constraint_to_java(code: &str) -> Option<&'static str> {
    CONSTRAINTS.iter().find(|(c, _)| *c == code).map(|(_, j)| *j)
}

pub fn boundary_from_index(index: usize) -> Option<BoundaryCondition> {
    BOUNDARY.get(index).copied()
}

pub fn boundary_to_index(bc: BoundaryCondition) -> usize {
    BOUNDARY
        .iter()
        .position(|b| *b == bc)
        .expect("every BoundaryCondition has a file-format index")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::failure::default_criterion_registry;
    use crate::plate::StiffenerGeometry;

    #[test]
    fn round_trip_every_mapping() {
        for (id, java) in CRITERIA {
            assert_eq!(criterion_to_java(id), Some(*java));
            assert_eq!(criterion_from_java(java), Some(*id));
        }
        for (key, java) in ADDITIONAL_VALUES {
            assert_eq!(additional_value_to_java(key), Some(*java));
            assert_eq!(additional_value_from_java(java), Some(*key));
        }
        for (kind, java) in D_MATRIX {
            assert_eq!(d_matrix_to_java(*kind), *java);
            assert_eq!(d_matrix_from_java(java), Some(*kind));
        }
        for (model, java) in MICRO_MODELS {
            assert_eq!(micro_model_to_java(*model), *java);
            assert_eq!(micro_model_from_java(java), Some(*model));
        }
        for (code, java) in STIFFENER_PROFILES {
            assert_eq!(stiffener_profile_to_java(code), Some(*java));
            assert_eq!(stiffener_profile_from_java(java), Some(*code));
        }
        for (ansatz, java) in ANSATZ {
            assert_eq!(ansatz_to_java(ansatz), java);
            assert_eq!(ansatz_from_java(java), Some(ansatz));
        }
        // Both names of the moved class are read, the old one is written.
        let moved = "de.elamx.clt.reservefactor.MinimalReserveFactorImplementation";
        assert_eq!(constraint_from_java(moved), Some("clt"));
        assert_eq!(constraint_to_java("clt"), Some(ALIASES[0].0));
        for (index, bc) in BOUNDARY.iter().enumerate() {
            assert_eq!(boundary_to_index(*bc), index);
            assert_eq!(boundary_from_index(index), Some(*bc));
        }
    }

    /// A criterion that can be calculated but not saved would lose data on the
    /// next write, so the two sets have to stay in step.
    #[test]
    fn every_registered_criterion_has_a_java_name() {
        for id in default_criterion_registry().keys() {
            assert!(
                criterion_to_java(id).is_some(),
                "Kriterium '{id}' hat keinen Java-Klassennamen"
            );
        }
    }

    #[test]
    fn every_d_matrix_kind_and_boundary_condition_is_mapped() {
        for kind in DMatrixKind::ALL {
            assert!(D_MATRIX.iter().any(|(k, _)| *k == kind), "{kind:?} fehlt");
        }
        for bc in BoundaryCondition::ALL {
            assert!(BOUNDARY.contains(&bc), "{bc:?} fehlt");
        }
        for model in Model::ALL {
            assert!(MICRO_MODELS.iter().any(|(m, _)| *m == model), "{model:?} fehlt");
        }
    }

    /// A profile that can be calculated but not written would be lost on the
    /// next save, so every variant needs a class name.
    #[test]
    fn every_stiffener_profile_is_mapped() {
        let all = [
            StiffenerGeometry::Direct { e: 0.0, i: 0.0, g: 0.0, j: 0.0, a: 0.0, rho: 0.0 },
            StiffenerGeometry::IProfile { w1: 0.0, t1: 0.0, e: 0.0, g: 0.0, rho: 0.0 },
            StiffenerGeometry::TProfile {
                w1: 0.0, t1: 0.0, w2: 0.0, t2: 0.0, e: 0.0, g: 0.0, rho: 0.0,
            },
        ];
        for geometry in all {
            assert!(
                stiffener_profile_to_java(geometry.code()).is_some(),
                "Profil '{}' hat keinen Java-Klassennamen",
                geometry.code()
            );
        }
    }

    #[test]
    fn unknown_names_are_rejected_rather_than_defaulted() {
        assert_eq!(criterion_from_java("de.example.NotACriterion"), None);
        assert_eq!(d_matrix_from_java("de.example.NotAService"), None);
        assert_eq!(stiffener_profile_from_java("de.example.NotAProfile"), None);
        assert_eq!(micro_model_from_java("de.example.NotAModel"), None);
        assert_eq!(boundary_from_index(99), None);
    }
}
