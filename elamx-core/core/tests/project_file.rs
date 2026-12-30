//! `.elamx` reading and writing, checked against the golden reference file.
//!
//! `tests/golden/reference.elamx` is the ideal fixture: it is a real file the
//! Java program accepted and calculated (that is what produced
//! `reference.txt`), and its contents are independently known from
//! `reference.input.json`, which a different generator wrote from the same
//! definition. So the reader is not compared against itself - it has to
//! reproduce what something else produced.

use elamx_core::clt::RadiusType;
use elamx_core::plate::Stiffener;
use elamx_core::project::{
    read_elamx, write_elamx, ComparisonState, ComparisonVariant, ImportNotice, LayerCriteriaEntry, LoadCaseRef, MatrixSpec, ReportTemplate,
    Project, ReadError, Snapshot, SnapshotLoadCase, StaleLayerCriteriaReason, Study, SweepSpec, Variation,
    NamedSandwich, SandwichPanel, SavedDraping, SavedDrapingInput, SavedDrapingVariant, WebExtension, WEB_EXTENSION_TAG,
};
use elamx_core::sandwich::{EdgeSupport, SandwichInput, SandwichMesh, SandwichStructure, SANDWICH_VALUES};
use elamx_core::cutout::CutoutInput;
use elamx_core::optimization::Constraint;
use elamx_core::plate::DeformationInput;
use elamx_core::spring_in::SpringInInput;
use serde_json::{json, Value};

fn golden_dir() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden").to_string()
}

fn reference_xml() -> String {
    std::fs::read_to_string(format!("{}/reference.elamx", golden_dir()))
        .expect("reference.elamx fehlt - siehe tests/golden/README.md")
}

fn reference_json() -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(format!("{}/reference.input.json", golden_dir()))
            .expect("reference.input.json fehlt"),
    )
    .expect("reference.input.json ist kein gültiges JSON")
}

/// Everything the reader extracts has to match what the generator wrote into
/// the JSON side of the same reference definition.
#[test]
fn reads_the_reference_file_as_the_generator_wrote_it() {
    let project = read_elamx(&reference_xml()).expect("reference.elamx muss lesbar sein");
    let expected = reference_json();

    let expected_materials = expected["materials"].as_object().unwrap();
    assert_eq!(project.materials.len(), expected_materials.len());
    for material in &project.materials {
        let e = &expected_materials[&material.id];
        assert_eq!(material.name, e["name"].as_str().unwrap(), "Name von {}", material.id);
        // A micromechanic material's five basic properties are RECOMPUTED on
        // read - the file stores what the models produced last time, and the
        // reference file deliberately stores a placeholder there instead (see
        // golden/generate.mjs). What the reader has to get right for them is
        // the definition; that the numbers come out as eLamX's do is
        // `material_data_matches_elamx`.
        let derived: &[&str] = match material.micro {
            Some(_) => &["e_par", "e_nor", "nue12", "g", "rho"],
            None => &[],
        };
        for (field, value) in [
            ("e_par", material.e_par),
            ("e_nor", material.e_nor),
            ("nue12", material.nue12),
            ("g", material.g),
            ("g13", material.g13),
            ("g23", material.g23),
            ("rho", material.rho),
            ("alpha_t_par", material.alpha_t_par),
            ("alpha_t_nor", material.alpha_t_nor),
            ("beta_par", material.beta_par),
            ("beta_nor", material.beta_nor),
            ("r_par_ten", material.r_par_ten),
            ("r_par_com", material.r_par_com),
            ("r_nor_ten", material.r_nor_ten),
            ("r_nor_com", material.r_nor_com),
            ("r_shear", material.r_shear),
        ] {
            if derived.contains(&field) {
                continue;
            }
            assert_eq!(value, e[field].as_f64().unwrap(), "{}.{field}", material.id);
        }

        if let Some(micro) = &material.micro {
            let em = &e["micro"];
            assert_eq!(micro.fibre_id, em["fibre_id"].as_str().unwrap(), "{}", material.id);
            assert_eq!(micro.matrix_id, em["matrix_id"].as_str().unwrap(), "{}", material.id);
            assert_eq!(micro.phi, em["phi"].as_f64().unwrap(), "{}", material.id);
            for (field, model) in [
                ("e_par_model", micro.e_par_model),
                ("e_nor_model", micro.e_nor_model),
                ("nue12_model", micro.nue12_model),
                ("g_model", micro.g_model),
                // Not stored by the format at all, so always the fallback.
                ("rho_model", micro.rho_model),
            ] {
                assert_eq!(
                    serde_json::to_value(model).unwrap(),
                    em[field],
                    "{}.{field}",
                    material.id
                );
            }
        } else {
            assert!(e["micro"].is_null(), "{}: unerwartete Mikromechanik", material.id);
        }

        let extras = e["additional_values"].as_object().unwrap();
        for (key, value) in extras {
            assert_eq!(
                material.additional_values.get(key).copied(),
                value.as_f64(),
                "{}: Zusatzwert {key}",
                material.id
            );
        }
    }

    let expected_laminates = expected["laminates"].as_array().unwrap();
    assert_eq!(project.laminates.len(), expected_laminates.len());
    for (entry, e) in project.laminates.iter().zip(expected_laminates) {
        let el = &e["laminate"];
        let lam = &entry.laminate;
        assert_eq!(lam.name, el["name"].as_str().unwrap());
        assert_eq!(lam.symmetric, el["symmetric"].as_bool().unwrap());
        assert_eq!(lam.with_middle_layer, el["with_middle_layer"].as_bool().unwrap());
        assert_eq!(lam.invert_z, el["invert_z"].as_bool().unwrap());
        assert_eq!(lam.offset, el["offset"].as_f64().unwrap());

        let expected_layers = el["layers"].as_array().unwrap();
        assert_eq!(lam.layers.len(), expected_layers.len(), "{}: Lagenzahl", lam.name);
        for (layer, el) in lam.layers.iter().zip(expected_layers) {
            // The generator writes raw angles; both sides reduce to -90..90 on
            // load, so compare against the reduced value.
            let raw = el["angle"].as_f64().unwrap();
            let reduced = {
                let sign = if raw < 0.0 { -1.0 } else { 1.0 };
                let mut a = raw.abs() % 180.0;
                if a > 90.0 {
                    a -= 180.0;
                }
                sign * a
            };
            assert_eq!(layer.angle(), reduced, "{}/{}: Winkel", lam.name, layer.name);
            assert_eq!(layer.thickness, el["thickness"].as_f64().unwrap());
            assert_eq!(layer.material_id, el["material_id"].as_str().unwrap());
            assert_eq!(layer.criterion_id.as_deref(), el["criterion_id"].as_str());
        }

        let expected_calcs = e["calculations"].as_array().unwrap();
        assert_eq!(entry.calculations.len(), expected_calcs.len(), "{}: Lastfälle", lam.name);
        for (calc, ec) in entry.calculations.iter().zip(expected_calcs) {
            assert_eq!(calc.name, ec["name"].as_str().unwrap());
            let el = &ec["loads"];
            for (field, value) in [
                ("n_x", calc.loads.n_x),
                ("n_y", calc.loads.n_y),
                ("n_xy", calc.loads.n_xy),
                ("m_x", calc.loads.m_x),
                ("m_y", calc.loads.m_y),
                ("m_xy", calc.loads.m_xy),
                ("delta_t", calc.loads.delta_t),
                ("delta_h", calc.loads.delta_h),
            ] {
                assert_eq!(value, el[field].as_f64().unwrap(), "{}: {field}", calc.name);
            }
            let use_strain: Vec<bool> = ec["use_strain"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_bool().unwrap())
                .collect();
            assert_eq!(calc.use_strain.to_vec(), use_strain, "{}: use_strain", calc.name);
        }

        let expected_bucklings = e["bucklings"].as_array().unwrap();
        assert_eq!(entry.bucklings.len(), expected_bucklings.len(), "{}: Beulanalysen", lam.name);
        for (buck, eb) in entry.bucklings.iter().zip(expected_bucklings) {
            assert_eq!(buck.name, eb["name"].as_str().unwrap());
            let ei = &eb["input"];
            assert_eq!(buck.input.length, ei["length"].as_f64().unwrap());
            assert_eq!(buck.input.width, ei["width"].as_f64().unwrap());
            assert_eq!(buck.input.n_x, ei["n_x"].as_f64().unwrap());
            assert_eq!(buck.input.n_y, ei["n_y"].as_f64().unwrap());
            assert_eq!(buck.input.n_xy, ei["n_xy"].as_f64().unwrap());
            assert_eq!(buck.input.m, ei["m"].as_u64().unwrap() as usize);
            assert_eq!(buck.input.n, ei["n"].as_u64().unwrap() as usize);
            assert_eq!(
                serde_json::to_value(buck.input.bc_x).unwrap(),
                ei["bc_x"],
                "{}: bc_x",
                buck.name
            );
            assert_eq!(serde_json::to_value(buck.input.bc_y).unwrap(), ei["bc_y"]);
            assert_eq!(
                serde_json::to_value(buck.input.d_matrix).unwrap(),
                ei["d_matrix"],
                "{}: Biegesteifigkeit",
                buck.name
            );
            // Through serde rather than comparing Values: the generator writes
            // whole numbers as integers, which are not == to the same f64 as
            // JSON values but deserialise into the same Stiffener.
            let expected: Vec<Stiffener> =
                serde_json::from_value(ei["stiffeners"].clone()).expect("Versteifungen");
            assert_eq!(buck.input.stiffeners, expected, "{}: Versteifungen", buck.name);
        }

        // Vibration has no batch output, so the reference file is the only
        // place its element is exercised at all - and the reason it is here is
        // that the same file, written back out by this crate, still opens in
        // the Java program (see golden/README.md).
        let expected_vibrations = e["vibrations"].as_array().unwrap();
        assert_eq!(
            entry.vibrations.len(),
            expected_vibrations.len(),
            "{}: Schwingungsanalysen",
            lam.name
        );
        for (analysis, ev) in entry.vibrations.iter().zip(expected_vibrations) {
            assert_eq!(analysis.name, ev["name"].as_str().unwrap());
            let ei = &ev["input"];
            assert_eq!(analysis.input.length, ei["length"].as_f64().unwrap());
            assert_eq!(analysis.input.width, ei["width"].as_f64().unwrap());
            assert_eq!(analysis.input.m, ei["m"].as_u64().unwrap() as usize);
            assert_eq!(analysis.input.n, ei["n"].as_u64().unwrap() as usize);
            assert_eq!(serde_json::to_value(analysis.input.bc_x).unwrap(), ei["bc_x"]);
            assert_eq!(serde_json::to_value(analysis.input.bc_y).unwrap(), ei["bc_y"]);
            assert_eq!(serde_json::to_value(analysis.input.d_matrix).unwrap(), ei["d_matrix"]);
            let expected: Vec<Stiffener> =
                serde_json::from_value(ei["stiffeners"].clone()).expect("Versteifungen");
            assert_eq!(analysis.input.stiffeners, expected, "{}: Versteifungen", analysis.name);
        }

        // Spring-In has no batch output either, and unlike vibration its
        // element carries a nested one with a Java class name in it - so this
        // is the only check that the model choice and its two properties
        // survive the file at all.
        let expected_spring_ins = e["spring_ins"].as_array().unwrap();
        assert_eq!(
            entry.spring_ins.len(),
            expected_spring_ins.len(),
            "{}: Spring-In-Analysen",
            lam.name
        );
        for (analysis, es) in entry.spring_ins.iter().zip(expected_spring_ins) {
            assert_eq!(analysis.name, es["name"].as_str().unwrap());
            let expected: SpringInInput =
                serde_json::from_value(es["input"].clone()).expect("Spring-In-Eingabe");
            assert_eq!(analysis.input, expected, "{}: Eingabe", analysis.name);
        }

        // Deformation, and with it `maxDisplacement` - an allowable the
        // analysis never reads and the optimiser does, so nothing would have
        // noticed it going missing.
        let expected_deformations = e["deformations"].as_array().unwrap();
        assert_eq!(
            entry.deformations.len(),
            expected_deformations.len(),
            "{}: Verformungsanalysen",
            lam.name
        );
        for (analysis, ed) in entry.deformations.iter().zip(expected_deformations) {
            assert_eq!(analysis.name, ed["name"].as_str().unwrap());
            let expected: DeformationInput =
                serde_json::from_value(ed["input"].clone()).expect("Verformungs-Eingabe");
            assert_eq!(
                analysis.input.max_displacement_z, expected.max_displacement_z,
                "{}: zulaessige Durchbiegung",
                analysis.name
            );
            assert_eq!(analysis.input.loads.len(), expected.loads.len(), "{}: Lasten", analysis.name);
            assert_eq!(analysis.input.m, expected.m);
            assert_eq!(analysis.input.n, expected.n);
        }

        // Cutouts carry a nested element with a Java class name and property
        // names of their own - `A`, `B` and the German `Terme` - so all four
        // shapes are in the reference file and all four come back here.
        let expected_cutouts = e["cutouts"].as_array().unwrap();
        assert_eq!(
            entry.cutouts.len(),
            expected_cutouts.len(),
            "{}: Ausschnitte",
            lam.name
        );
        for (analysis, ec) in entry.cutouts.iter().zip(expected_cutouts) {
            assert_eq!(analysis.name, ec["name"].as_str().unwrap());
            let expected: CutoutInput =
                serde_json::from_value(ec["input"].clone()).expect("Ausschnitt-Eingabe");
            assert_eq!(analysis.input, expected, "{}: Eingabe", analysis.name);
        }

        let expected_lpf = e["last_ply_failures"].as_array().unwrap();
        assert_eq!(
            entry.last_ply_failures.len(),
            expected_lpf.len(),
            "{}: Last-Ply-Failure-Analysen",
            lam.name
        );
        for (analysis, el) in entry.last_ply_failures.iter().zip(expected_lpf) {
            assert_eq!(analysis.name, el["name"].as_str().unwrap());
            let ei = &el["input"];
            let loads = &ei["loads"];
            for (field, value) in [
                ("n_x", analysis.input.loads.n_x),
                ("n_y", analysis.input.loads.n_y),
                ("n_xy", analysis.input.loads.n_xy),
                ("m_x", analysis.input.loads.m_x),
                ("m_y", analysis.input.loads.m_y),
                ("m_xy", analysis.input.loads.m_xy),
            ] {
                assert_eq!(value, loads[field].as_f64().unwrap(), "{}: {field}", analysis.name);
            }
            assert_eq!(
                analysis.input.degradation_factor,
                ei["degradation_factor"].as_f64().unwrap(),
                "{}: Degradationsfaktor",
                analysis.name
            );
            assert_eq!(
                analysis.input.epsilon_crit,
                ei["epsilon_crit"].as_f64().unwrap(),
                "{}: Grenzdehnung",
                analysis.name
            );
            assert_eq!(analysis.input.j_a, ei["j_a"].as_f64().unwrap(), "{}: jA", analysis.name);
            assert_eq!(
                analysis.input.degrade_all_on_fibre_failure,
                ei["degrade_all_on_fibre_failure"].as_bool().unwrap(),
                "{}: degradeAllOnFibreFailure",
                analysis.name
            );
        }
    }
}

/// Writing what was read and reading it again must land in the same place -
/// otherwise a save silently degrades the project.
#[test]
fn write_then_read_is_lossless() {
    // The parameters the file lacks are in the written one, so only the first
    // reading has something to say about them.
    let first = Project { import_notices: Vec::new(), ..read_elamx(&reference_xml()).unwrap() };
    let xml = write_elamx(&first);
    let second = read_elamx(&xml).expect("selbst geschriebenes .elamx muss lesbar sein");

    assert_eq!(
        serde_json::to_value(&first).unwrap(),
        serde_json::to_value(&second).unwrap(),
        "Projekt nach Schreiben und erneutem Lesen nicht identisch"
    );

    // And a second write is byte-identical, so repeated saves produce no diff.
    assert_eq!(xml, write_elamx(&second), "zweites Schreiben weicht ab");
}

/// `<optimizations>` is a PROJECT-level section, and the only module element
/// the Java batch mode does NOT read back.
///
/// That is worth knowing before trusting it: for every other module, a
/// rewritten reference file that the batch computes identically proves the
/// original parsed every tag, because a wrong one throws and truncates the
/// output. Breaking the optimizer class name or the angle count here changes
/// nothing in the batch output - the batch does not register the optimisation
/// module's load hook at all. So this section is transcribed from
/// `OptimizationLoadSaveHookImpl` and checked here, and nowhere else.
#[test]
fn reads_the_optimizations_section() {
    let project = read_elamx(&reference_xml()).expect("reference.elamx muss lesbar sein");
    let expected = reference_json();
    let expected_optimizations = expected["optimizations"].as_array().unwrap();

    assert_eq!(project.optimizations.len(), expected_optimizations.len(), "Optimierungen");
    for (found, e) in project.optimizations.iter().zip(expected_optimizations) {
        assert_eq!(found.name, e["name"].as_str().unwrap());
        assert_eq!(found.optimizer, e["optimizer"].as_str().unwrap(), "{}", found.name);
        assert_eq!(found.angle_type, e["angle_type"].as_i64().unwrap() as i32, "{}", found.name);

        let ei = &e["input"];
        assert_eq!(found.input.material_id, ei["material_id"].as_str().unwrap());
        assert_eq!(found.input.criterion_id, ei["criterion_id"].as_str().unwrap());
        assert_eq!(found.input.thickness, ei["thickness"].as_f64().unwrap());
        assert_eq!(found.input.symmetric, ei["symmetric"].as_bool().unwrap());

        let angles: Vec<f64> = ei["angles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert_eq!(found.input.angles, angles, "{}: Winkel", found.name);

        let expected_constraints: Vec<Constraint> =
            serde_json::from_value(ei["constraints"].clone()).expect("Anforderungen");
        assert_eq!(
            serde_json::to_value(&found.input.constraints).unwrap(),
            serde_json::to_value(&expected_constraints).unwrap(),
            "{}: Anforderungen",
            found.name
        );
    }

    // All four optimisers and all four constraint kinds are in the file, so
    // every Java class name the section uses is exercised.
    let optimizers: Vec<&str> = project.optimizations.iter().map(|o| o.optimizer.as_str()).collect();
    for expected in ["sequential", "todoroki", "genetic", "exhaustive"] {
        assert!(optimizers.contains(&expected), "{expected} fehlt");
    }
    let kinds: Vec<String> = project
        .optimizations
        .iter()
        .flat_map(|o| o.input.constraints.iter())
        .map(|c| match c {
            Constraint::Clt { .. } => "clt",
            Constraint::Buckling { .. } => "buckling",
            Constraint::Deformation { .. } => "deformation",
            Constraint::PressureVessel { .. } => "pressure_vessel",
            Constraint::Tube { .. } => "tube",
        })
        .map(str::to_string)
        .collect();
    for expected in ["clt", "buckling", "deformation", "pressure_vessel"] {
        assert!(kinds.iter().any(|k| k == expected), "{expected} fehlt");
    }
}

/// The section written back out, character for character.
///
/// Every other element in the file is checked by its meaning: read it, write
/// it, read it again, and run the original over it. This one cannot be, so it
/// is checked against the text the generator wrote - which is the only place
/// the indentation of a constraint body is stated by something other than this
/// writer. That is not pedantry: the first version of the writer indented
/// those bodies four spaces too deep, and nothing else in the suite minded.
#[test]
fn writes_the_optimizations_section_exactly_as_the_reference_has_it() {
    let reference = reference_xml();
    let written = write_elamx(&read_elamx(&reference).unwrap());
    assert_eq!(section(&written, "optimizations"), section(&reference, "optimizations"));
}

/// The `<tag>` .. `</tag>` block, with everything between it.
fn section(xml: &str, tag: &str) -> String {
    let start = xml.find(&format!("<{tag}>")).expect("Abschnitt fehlt");
    let end = xml.find(&format!("</{tag}>")).expect("Abschnittsende fehlt");
    xml[start..end].to_string()
}

/// A project written here has to be readable by the original, so the element
/// and attribute names must be exactly the ones eLamX expects.
#[test]
fn written_file_uses_the_original_element_names() {
    let xml = write_elamx(&read_elamx(&reference_xml()).unwrap());
    for expected in [
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<elamx version=",
        "<laminates>",
        "<laminate invert_z=",
        "with_middle_layer=",
        "<layer name=",
        "<thickness>",
        "<criterion>de.elamx.laminate.failure.Puck</criterion>",
        "<calculation name=",
        "<useStrain0>",
        "<deltat>",
        "<buckling name=",
        "<dmatrixservice>de.elamx.clt.plate.dmatrix.DtildeDMatrixServiceImpl</dmatrixservice>",
        "<vibration name=",
        "<deformation name=",
        "<maxDisplacement>",
        "<surfaceLoad_const_full name=",
        "<pointload name=",
        "<optimizations>",
        "<optimization name=",
        "<angletype>",
        "<symmetriclaminat>",
        "<angles number=",
        "<minimalReserverFactorCalculator classname=\"de.elamx.clt.optimization.MinimalReserveFactorImplementation\">",
        "classname=\"de.elamx.clt.plate.MinimalBucklingReserveFactorImpl\"",
        "classname=\"de.elamx.clt.plate.MinimalDeformationReserveFactorImpl\"",
        "classname=\"de.elamx.clt.pressurevessel.optimization.MinimalReserveFactorImplementation\"",
        "<optimizer>de.elamx.clt.optimization.sda.SequentialDecisionApproach</optimizer>",
        "<cutout name=",
        "<n_xx>",
        "<val>",
        "<CutoutGeometry name=\"Circular cutout\" classname=\"de.elamx.clt.cutout.CircularCutoutGeometry\">",
        "classname=\"de.elamx.clt.plate.AdditionalCutoutGeometries.EllipticalCutoutGeometry\"",
        "classname=\"de.elamx.clt.plate.AdditionalCutoutGeometries.SquareCutoutGeometry\"",
        "classname=\"de.elamx.clt.plate.AdditionalCutoutGeometries.RectangularCutoutGeometry\"",
        "<Terme>",
        "<springIn name=",
        "<alphat_thick>",
        "<zeroDegAsCircumDir>",
        "<SpringInModel name=\"Simple Radford Model\" classname=\"de.elamx.clt.springin.SimpleRadfordSpringInModel\">",
        "classname=\"de.elamx.clt.springin.additionalmodels.EnhancedRadfordSpringInModel\"",
        "<eps_cr>",
        "<eps_cu>",
        "<Stiffener name=\"Frei-x\" classname=\"de.elamx.clt.plateui.stiffenerui.DefaultStiffenerProperties\">",
        "classname=\"de.elamx.clt.plate.AdditionalStiffeners.I_StiffenerProperties\"",
        "classname=\"de.elamx.clt.plate.AdditionalStiffeners.T_StiffenerProperties\"",
        "<lastplyfailure name=",
        "<degradationFactor>",
        "<degradeAllOnFibreFailure>",
        "<epsilon_crit>",
        "<j_a>",
        "<material class=\"de.elamx.laminate.DefaultMaterial\"",
        "<Epar>",
        "<de.elamx.laminate.failure.Puck.pspd>",
    ] {
        assert!(xml.contains(expected), "geschriebene Datei enthält nicht {expected:?}");
    }
}

const MINIMAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<elamx version="1">
    <laminates>
        <laminate invert_z="false" name="L" offset="0.0" symmetric="false" uuid="lam" with_middle_layer="false">
            <layer name="Lage 1" uuid="l1">
                <thickness>0.125</thickness>
                <angle>0.0</angle>
                <material>mat</material>
                <criterion>CRITERION</criterion>
            </layer>
            <plugindaten name="Fremdmodul">
                <wert>-120.0</wert>
                <winkel>90.0</winkel>
            </plugindaten>
        </laminate>
    </laminates>
    <materials>
        <material class="de.elamx.laminate.DefaultMaterial" name="M" uuid="mat">
            <Epar>141000.0</Epar>
            <Enor>9340.0</Enor>
            <nue12>0.35</nue12>
            <G>4500.0</G>
            <de.fremd.plugin.EigenesKriterium.kennwert>53.0</de.fremd.plugin.EigenesKriterium.kennwert>
        </material>
    </materials>
</elamx>
"#;

fn minimal_with(criterion: &str) -> String {
    MINIMAL.replace("CRITERION", criterion)
}

/// Module data from modules this crate cannot calculate must survive a
/// read/write cycle - otherwise opening a desktop project in the web version
/// and saving it would quietly delete the rest of the user's work.
#[test]
fn keeps_module_data_it_cannot_interpret() {
    let project = read_elamx(&minimal_with("de.elamx.laminate.failure.Puck")).unwrap();
    let kept = &project.laminates[0].unsupported_modules;
    assert_eq!(kept.len(), 1);
    // Every module eLamX itself ships is read by now, so the stand-in is an
    // invented one. That is not a weaker test: what it checks is the
    // mechanism that protects a module this crate has never heard of - a
    // future eLamX version's, or a separately deployed plugin's - and an
    // invented tag is exactly that case.
    assert_eq!(kept[0].tag, "plugindaten");

    let xml = write_elamx(&project);
    assert!(xml.contains("<plugindaten name=\"Fremdmodul\">"));
    assert!(xml.contains("<wert>-120.0</wert>"));
    assert!(xml.contains("<winkel>90.0</winkel>"));
}

/// The same promise one level up. `<fibres>`, `<matrices>` and
/// `<optimizations>` hang off the root, not off a laminate, so the per-laminate
/// carry-through never saw them - and a real project opened in the web version
/// and saved again came back without its fibre materials.
#[test]
fn keeps_project_sections_it_cannot_interpret() {
    // `<optimizations>` used to be the stand-in here and is read properly
    // now, so this is a section eLamX does not have - which is the case the
    // mechanism exists for: a future version's, or a plugin's.
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<elamx version="1">
    <laminates/>
    <materials/>
    <fremdabschnitt>
        <eintrag name="Test"/>
    </fremdabschnitt>
</elamx>"#;

    let project = read_elamx(xml).unwrap();
    let tags: Vec<&str> = project
        .unsupported_sections
        .iter()
        .map(|s| s.tag.as_str())
        .collect();
    assert_eq!(tags, ["fremdabschnitt"]);

    let written = write_elamx(&project);
    assert!(written.contains("<eintrag name=\"Test\"/>"));

    // And once more, so that saving a file that this version wrote does not
    // lose them either.
    let again = read_elamx(&written).unwrap();
    assert_eq!(again.unsupported_sections.len(), 1);
}

/// Fibres and matrices used to travel as raw XML, which kept them alive but
/// left them unreadable. They are real objects now, and this is the check that
/// the promotion did not cost the round trip that the raw form guaranteed.
#[test]
fn reads_and_writes_fibres_and_matrices() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<elamx version="1">
    <laminates/>
    <materials/>
    <fibres>
        <fibre class="de.elamx.micromechanics.Fiber" name="Neues Fasermaterial" uuid="9fec">
            <Epar>230000.0</Epar>
            <Enor>15000.0</Enor>
            <nue12>0.23</nue12>
            <G>30000.0</G>
            <G13>0.0</G13>
            <G23>0.0</G23>
            <rho>1.8E-9</rho>
            <alphaTPar>-5.0E-7</alphaTPar>
            <alphaTNor>1.0E-5</alphaTNor>
            <betaPar>0.0</betaPar>
            <betaNor>0.0</betaNor>
        </fibre>
    </fibres>
    <matrices>
        <matrix class="de.elamx.micromechanics.Matrix" name="Neues Matrixmaterial" uuid="1a2b">
            <E>3400.0</E>
            <nue>0.35</nue>
            <rho>1.2E-9</rho>
            <alpha>6.5E-5</alpha>
            <beta>0.3</beta>
        </matrix>
    </matrices>
</elamx>"#;

    let project = read_elamx(xml).unwrap();
    assert_eq!(project.fibres.len(), 1);
    assert_eq!(project.matrices.len(), 1);
    assert_eq!(project.fibres[0].name, "Neues Fasermaterial");
    assert_eq!(project.fibres[0].e_par, 230000.0);
    assert_eq!(project.fibres[0].alpha_t_par, -5.0e-7);
    assert_eq!(project.matrices[0].e, 3400.0);
    assert_eq!(project.matrices[0].alpha, 6.5e-5);
    // The shear modulus is derived rather than stored.
    assert!((project.matrices[0].g() - 3400.0 / 2.7).abs() < 1e-9);

    // They are no longer raw sections, and the round trip still holds.
    assert!(project.unsupported_sections.is_empty());
    let written = write_elamx(&project);
    let matrix_block = written
        .split_once("<matrices>")
        .and_then(|(_, rest)| rest.split_once("</matrices>"))
        .expect("<matrices> im geschriebenen Projekt")
        .0;
    assert!(
        !matrix_block.contains("<G>"),
        "eLamX schreibt kein <G> in ein Matrixmaterial"
    );
    let again = read_elamx(&written).unwrap();
    assert_eq!(again.fibres, project.fibres);
    assert_eq!(again.matrices, project.matrices);
    assert_eq!(written, write_elamx(&again));
}

/// Likewise for material parameters belonging to criteria this crate does not
/// know: they are not ours to discard.
///
/// Every parameter eLamX itself registers is named in `naming` by now - the FEA
/// modules were the last of them - so the stand-in is an invented one, the same
/// way `keeps_module_data_it_cannot_interpret` uses an invented module. What it
/// checks is the mechanism for a parameter this crate has never heard of: a
/// future eLamX version's, or a separately deployed plugin's.
#[test]
fn keeps_material_parameters_of_unported_criteria() {
    let project = read_elamx(&minimal_with("de.elamx.laminate.failure.Puck")).unwrap();
    let key = "de.fremd.plugin.EigenesKriterium.kennwert";
    assert_eq!(project.materials[0].additional_values.get(key), Some(&53.0));
    assert!(write_elamx(&project).contains(&format!("<{key}>53.0</{key}>")));
}

/// A material catalogue file opens even though three of the tags it may carry
/// hold text.
///
/// `MaterialDataBase.getMaterialsFromFile` reads `fibreName`, `fibreType`,
/// `matrixName`, `matrixType` and `type` when a user points eLamX at their own
/// `.elamx` as a catalogue. They say where a ply came from, not how it
/// behaves, so this reader skips them - but it has to skip them deliberately:
/// every other unknown tag is a criterion parameter and is read as a number,
/// and "AS4" is not one.
#[test]
fn reads_a_material_carrying_the_catalogue_description_tags() {
    let xml = minimal_with("de.elamx.laminate.failure.Puck").replace(
        "<G>4500.0</G>",
        "<G>4500.0</G>
            <fibreType>C</fibreType>
            <fibreName>AS4</fibreName>
            <matrixType>EP</matrixType>
            <matrixName>3501-6</matrixName>
            <type>0</type>",
    );
    let project = read_elamx(&xml).expect("Katalogdatei muss lesbar sein");
    let material = &project.materials[0];
    assert_eq!(material.e_par, 141000.0);
    // And they do not turn into criterion parameters on the way through.
    for tag in ["fibreName", "fibreType", "matrixName", "matrixType", "type"] {
        assert!(
            !material.additional_values.contains_key(tag),
            "{tag} sollte kein Zusatzwert sein"
        );
    }
}

/// Java reads every boolean in the format with `Boolean.parseBoolean`, where
/// anything that is not the word "true" - including a missing element - means
/// false; this reader has to agree, or a project would come back with a
/// different analysis than it was saved with. Checked on last-ply-failure's
/// flag, which was the first one the format had; spring-in's two follow the
/// same path.
#[test]
fn reads_the_last_ply_failure_flag_the_way_java_parses_it() {
    let with_flag = |value: &str| {
        MINIMAL
            .replace("CRITERION", "de.elamx.laminate.failure.Puck")
            .replace(
                "<plugindaten name=\"Fremdmodul\">\n                <wert>-120.0</wert>\n                <winkel>90.0</winkel>\n            </plugindaten>",
                &format!(
                    "<lastplyfailure name=\"LPF\">\n                <n_x>1.0</n_x>\n                <n_y>0.0</n_y>\n                <n_xy>0.0</n_xy>\n                <m_x>0.0</m_x>\n                <m_y>0.0</m_y>\n                <m_xy>0.0</m_xy>\n                <degradationFactor>1.0E-6</degradationFactor>\n                {value}\n                <epsilon_crit>0.003</epsilon_crit>\n                <j_a>1.0</j_a>\n            </lastplyfailure>"
                ),
            )
    };

    for (element, expected) in [
        ("<degradeAllOnFibreFailure>true</degradeAllOnFibreFailure>", true),
        ("<degradeAllOnFibreFailure>false</degradeAllOnFibreFailure>", false),
        ("<degradeAllOnFibreFailure>ja</degradeAllOnFibreFailure>", false),
        ("", false),
    ] {
        let project = read_elamx(&with_flag(element)).unwrap_or_else(|e| panic!("{element:?}: {e}"));
        let analysis = &project.laminates[0].last_ply_failures[0];
        assert_eq!(
            analysis.input.degrade_all_on_fibre_failure, expected,
            "{element:?}"
        );
        assert_eq!(analysis.input.loads.n_x, 1.0);
        assert_eq!(analysis.input.loads.delta_t, 0.0, "die Analyse kennt keine Temperaturlast");
    }
}

/// The pressure vessel stores its radius type as the Java constant's own value
/// (1 inner / 2 mean / 4 outer), not as an index into a list - a distinction
/// that only shows up when a file written elsewhere is read back.
#[test]
fn reads_and_writes_the_pressure_vessel_radius_types() {
    for (stored, expected) in [
        ("1", RadiusType::Inner),
        ("2", RadiusType::Mean),
        ("4", RadiusType::Outer),
    ] {
        let xml = MINIMAL
            .replace("CRITERION", "de.elamx.laminate.failure.Puck")
            .replace(
                "<plugindaten name=\"Fremdmodul\">
                <wert>-120.0</wert>
                <winkel>90.0</winkel>
            </plugindaten>",
                &format!(
                    "<pressurevessel name=\"Kessel\">
                <pressure>0.5</pressure>
                <radius>250.0</radius>
                <radiustype>{stored}</radiustype>
            </pressurevessel>"
                ),
            );

        let project = read_elamx(&xml).unwrap_or_else(|e| panic!("radiustype {stored}: {e}"));
        let vessel = &project.laminates[0].pressure_vessels[0];
        assert_eq!(vessel.name, "Kessel");
        assert_eq!(vessel.input.radius_type, expected);
        assert_eq!(vessel.input.pressure, 0.5);
        assert_eq!(vessel.input.radius, 250.0);

        // And back out under the same numbering, so the desktop reads what it
        // wrote.
        let written = write_elamx(&project);
        assert!(written.contains(&format!("<radiustype>{stored}</radiustype>")));
        assert!(written.contains("<pressurevessel name=\"Kessel\">"));
    }
}

/// An unknown radius type is refused rather than quietly analysed about some
/// other radius - the same rule the criterion names follow.
#[test]
fn rejects_an_unknown_pressure_vessel_radius_type() {
    let xml = MINIMAL
        .replace("CRITERION", "de.elamx.laminate.failure.Puck")
        .replace(
            "<plugindaten name=\"Fremdmodul\">
                <wert>-120.0</wert>
                <winkel>90.0</winkel>
            </plugindaten>",
            "<pressurevessel name=\"Kessel\">
                <pressure>0.5</pressure>
                <radius>250.0</radius>
                <radiustype>3</radiustype>
            </pressurevessel>",
        );
    assert!(matches!(read_elamx(&xml), Err(ReadError::Unknown { .. })));
}

/// The Java loader substitutes Puck for a criterion it cannot resolve, without
/// telling anyone. Doing the same here would mean silently calculating against
/// a different criterion than the file asked for.
#[test]
fn rejects_an_unknown_criterion_instead_of_defaulting_to_puck() {
    let error = read_elamx(&minimal_with("de.example.NotACriterion")).unwrap_err();
    match error {
        ReadError::Unknown { value, .. } => assert_eq!(value, "de.example.NotACriterion"),
        other => panic!("falscher Fehler: {other:?}"),
    }
}

#[test]
fn reports_a_layer_pointing_at_a_missing_material() {
    let xml = minimal_with("de.elamx.laminate.failure.Puck").replace("<material>mat</material>", "<material>weg</material>");
    match read_elamx(&xml).unwrap_err() {
        ReadError::UnknownMaterial { material, .. } => assert_eq!(material, "weg"),
        other => panic!("falscher Fehler: {other:?}"),
    }
}

#[test]
fn reports_malformed_and_foreign_documents() {
    assert!(matches!(read_elamx("<nope"), Err(ReadError::Xml(_))));
    assert!(matches!(
        read_elamx("<other></other>"),
        Err(ReadError::NotAnElamxFile)
    ));
    let missing = minimal_with("de.elamx.laminate.failure.Puck").replace("<Epar>141000.0</Epar>", "");
    assert!(matches!(read_elamx(&missing), Err(ReadError::Missing { .. })));
    let nan = minimal_with("de.elamx.laminate.failure.Puck").replace("141000.0", "viel");
    assert!(matches!(read_elamx(&nan), Err(ReadError::NotANumber { .. })));
}

/// A document that exists only to be deep. Ten thousand levels are forty
/// kilobytes and used to overflow the parser's stack - an abort, not an
/// error, in the browser's worker as on the desktop.
#[test]
fn refuses_a_document_nested_deeper_than_any_elamx_file() {
    let depth = 100_000;
    let xml = format!("<elamx>{}{}</elamx>", "<a>".repeat(depth), "</a>".repeat(depth));
    assert!(matches!(read_elamx(&xml), Err(ReadError::TooDeep { .. })));
    assert!(matches!(
        elamx_core::project::read_elamxb(&xml),
        Err(ReadError::TooDeep { .. })
    ));

    // The count must not be fooled by what only looks like an element, nor
    // count an empty element as a level: the reference file still opens.
    let reference = reference_xml();
    assert!(read_elamx(&reference).is_ok());
    let many = "<a>".repeat(100);
    let decorated = reference.replacen(
        "<laminates>",
        &format!("<laminates><!-- {many} --><x attr=\"{}\"/><![CDATA[{many}]]>", ">".repeat(100)),
        1,
    );
    assert!(read_elamx(&decorated).is_ok());
}

/// The count of `<angles number="N">` is the file's say-so. Reserving N
/// entries up front aborted on the allocation for a large N before the
/// missing `<angle0>` could be reported.
#[test]
fn an_absurd_angle_count_is_a_missing_angle_not_an_abort() {
    let xml = reference_xml().replacen("<angles number=\"4\">", "<angles number=\"99999999999999\">", 1);
    assert!(matches!(read_elamx(&xml), Err(ReadError::Missing { .. })));
}

/// Counts, indices and codes have to be whole numbers. Cast with `as`, an
/// edge condition of -1 became index 0 - simply supported - and a term count
/// of 2.5 became 2, both without a word.
#[test]
fn counts_and_codes_must_be_whole_numbers() {
    let reference = reference_xml();
    for (from, to) in [("<m>10</m>", "<m>2.5</m>"), ("<bcx>0</bcx>", "<bcx>-1</bcx>")] {
        let xml = reference.replacen(from, to, 1);
        assert!(
            matches!(read_elamx(&xml), Err(ReadError::NotAWholeNumber { .. })),
            "{to}: {:?}",
            read_elamx(&xml).err()
        );
    }
    // Written as a float, a whole number is still one.
    assert!(read_elamx(&reference.replacen("<m>10</m>", "<m>10.0</m>", 1)).is_ok());
}

/// The optimiser and its criterion arrive as text in the project JSON, so an
/// unknown one is data, not a broken invariant. The writer used to `expect`
/// on both and take the whole save down; it now falls back on the format's
/// defaults, as it always has for a layer's criterion.
#[test]
fn an_unknown_optimizer_or_criterion_is_written_as_the_default() {
    let mut project = read_elamx(&reference_xml()).unwrap();
    assert!(!project.optimizations.is_empty());
    project.optimizations[0].optimizer = "bogus".into();
    project.optimizations[0].input.criterion_id = "bogus".into();
    let xml = write_elamx(&project);
    assert!(xml.contains("<optimizer>de.elamx.clt.optimization.sda.SequentialDecisionApproach</optimizer>"));
    assert!(read_elamx(&xml).is_ok());
}

/// An empty project is a valid document, and the round trip has to hold for it
/// too - that is the state a new session starts from.
#[test]
fn handles_an_empty_project() {
    let empty = Project {
        version: "1".into(),
        ..Default::default()
    };
    let xml = write_elamx(&empty);
    let back = read_elamx(&xml).expect("leeres Projekt muss lesbar sein");
    assert!(back.materials.is_empty());
    assert!(back.laminates.is_empty());
    assert_eq!(back.version, "1");
}

// ---------------------------------------------------------------------------
// <webExtension>
// ---------------------------------------------------------------------------

/// Every field the extension keeps as it is. `layer_criteria` is not one of
/// them: the reader moves it onto the layers - see the layer-criteria tests
/// further down.
fn full_extension() -> WebExtension {
    WebExtension {
        // Opaque today, so any JSON has to come back as it went in - including
        // strings that would end a CDATA section or look like eLamX's tags.
        // Names and ids are free text, so they may end a CDATA section or look
        // like one of eLamX's tags - and still have to come back as they went.
        studies: vec![
            Study {
                id: "s1".into(),
                name: "Studie ]]> <laminate>".into(),
                kind: "matrix".into(),
                matrix: Some(MatrixSpec {
                    laminates: vec!["lam-1".into(), "lam-2".into()],
                    columns: "criterion".into(),
                    load_cases: vec![LoadCaseRef {
                        laminate_uuid: "lam-1".into(),
                        load_case_index: 0,
                        load_case_name: "Zug".into(),
                    }],
                    criteria: vec!["puck".into(), "tsai_wu".into()],
                    output: "lpf".into(),
                    transpose: true,
                }),
                sweep: None,
            },
            Study {
                id: "s2".into(),
                name: "Winkel".into(),
                kind: "sweep".into(),
                matrix: None,
                sweep: Some(SweepSpec {
                    laminate_uuid: "lam-1".into(),
                    load_case: Some(LoadCaseRef {
                        laminate_uuid: "lam-1".into(),
                        load_case_index: 1,
                        load_case_name: "Druck".into(),
                    }),
                    x: Variation {
                        kind: "angle".into(),
                        layers: vec!["layer-a".into()],
                        negated: vec!["layer-b".into()],
                        from: -90.0,
                        to: 90.0,
                        steps: 37,
                        ..Variation::default()
                    },
                    y: Some(Variation {
                        kind: "plate".into(),
                        dim: "a".into(),
                        from: 100.0,
                        to: 900.0,
                        steps: 5,
                        ..Variation::default()
                    }),
                    outputs: vec!["min_rf".into(), "buckling_factor".into()],
                    plies: 24,
                    fractions: [0.4, 0.4, 0.2],
                }),
            },
        ],
        snapshots: vec![Snapshot {
            id: "snap".into(),
            name: "Stand ]]> <layer>".into(),
            at: "2026-09-24T10:00:00.000Z".into(),
            laminate: read_elamx(&reference_xml()).unwrap().laminates[0].laminate.clone(),
            // Typed-in materials: a micromechanic one's derived moduli carry
            // seventeen digits, and serde_json (without `float_roundtrip`)
            // may read those back one unit in the last place off - harmless
            // for a snapshot, whose results are recomputed, but not equal.
            materials: read_elamx(&reference_xml()).unwrap().materials.into_iter().filter(|m| m.micro.is_none()).collect(),
            load_case: SnapshotLoadCase {
                name: "Zug".into(),
                dof_values: vec![1000.0, 0.0, 0.0, 0.0, 0.0, 1e-3],
                use_strain: vec![false, false, false, false, false, true],
                delta_t: -80.0,
                delta_h: 0.0,
                keep_hygrothermal_constant: true,
                transverse: elamx_core::detail::interlaminar::TransverseForces { q_x: 12.5, q_y: 0.0 },
            },
            key_figures: [("min_rf".to_string(), 1.25), ("ex".to_string(), 51234.5)].into_iter().collect(),
        }],
        report_templates: vec![ReportTemplate {
            name: "Prüfbericht ]]> <laminate>".into(),
            sections: vec!["abd".into(), "layerResults".into()],
            left_out: Some(vec!["proofs".into()]),
            laminates: vec!["lam-1".into()],
            load_cases: "all".into(),
            detail: "derivation".into(),
            paper: "letter".into(),
            author: "A. Prüfer".into(),
            signature: true,
        }],
        comparison: Some(ComparisonState {
            variants: vec![
                ComparisonVariant {
                    laminate_uuid: "lam-1".into(),
                    load_case_index: 1,
                    load_case_name: "Zug & Druck".into(),
                    snapshot_id: None,
                },
                ComparisonVariant {
                    laminate_uuid: String::new(),
                    load_case_index: 0,
                    load_case_name: String::new(),
                    snapshot_id: Some("snap".into()),
                },
            ],
        }),
        stacking_rule_settings: Some(elamx_core::stacking_rules::RuleSettings { min_fraction: 0.125, max_consecutive: 3 }),
        drapings: vec![SavedDraping {
            name: "Kuppel".into(),
            input: SavedDrapingInput {
                variants: vec![
                    SavedDrapingVariant {
                        body: "dome".into(),
                        dimensions: vec![125.0, 25.0, 70.0],
                        start_u: 0.25,
                        spacing: 5.5,
                        fabric: "unidirectional".into(),
                        ..Default::default()
                    };
                    2
                ],
                compare: true,
                kept: vec![SavedDrapingVariant::default()],
                locking_angle: 45.0,
                quantity: "warp".into(),
            },
        }],
        ..WebExtension::new()
    }
}

fn project_with(extension: Option<WebExtension>) -> Project {
    Project {
        web_extension: extension,
        ..read_elamx(&reference_xml()).unwrap()
    }
}

#[test]
fn web_extension_round_trips_every_field() {
    let xml = write_elamx(&project_with(Some(full_extension())));
    let back = read_elamx(&xml).expect("Datei mit Erweiterung muss lesbar sein");
    assert_eq!(back.web_extension, Some(full_extension()));
    assert!(back.import_notices.is_empty(), "{:?}", back.import_notices);
    assert!(
        back.unsupported_sections.iter().all(|s| s.tag != WEB_EXTENSION_TAG),
        "eine lesbare Erweiterung ist kein Fremdabschnitt"
    );
    // And stable: saving what was read gives the same file.
    assert_eq!(write_elamx(&back), xml);
}

/// eLamX 3.x finds its sections with `getElementsByTagName`, which searches
/// every descendant. Nothing of the extension may therefore look like an
/// element - not even a user-typed name that happens to contain one.
#[test]
fn web_extension_contains_no_element_elamx_could_mistake_for_its_own() {
    let xml = write_elamx(&project_with(Some(full_extension())));
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let extension = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name(WEB_EXTENSION_TAG))
        .expect("Erweiterung geschrieben");
    assert_eq!(extension.attribute("schema"), Some("1"));
    assert_eq!(extension.descendants().filter(|n| n.is_element()).count(), 1);
}

/// A project that uses no web-only feature has to be written exactly as it was
/// before the extension existed - otherwise every desktop file opened and saved
/// in the web version would come back with a diff.
#[test]
fn an_empty_web_extension_is_not_written() {
    let without = write_elamx(&project_with(None));
    let empty = write_elamx(&project_with(Some(WebExtension::new())));
    assert_eq!(without, empty);
    assert!(!without.contains(WEB_EXTENSION_TAG));
    assert_eq!(read_elamx(&without).unwrap().web_extension, None);
}

/// Java's writer is free to turn the CDATA section into escaped text; both are
/// the same XML and both have to read.
#[test]
fn reads_a_web_extension_stored_as_escaped_text() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<elamx version="1">
    <laminates/>
    <materials/>
    <webExtension schema="1">{&quot;schema&quot;:1,&quot;comparison&quot;:{&quot;variants&quot;:[]}}</webExtension>
</elamx>"#;
    let project = read_elamx(xml).unwrap();
    assert_eq!(
        project.web_extension,
        Some(WebExtension {
            comparison: Some(ComparisonState::default()),
            ..WebExtension::new()
        })
    );
}

fn with_raw_extension(element: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<elamx version=\"1\">\n    <laminates/>\n    <materials/>\n    {element}\n</elamx>\n"
    )
}

/// A newer version's extension is neither interpreted nor lost: it travels as
/// it came, the user is told, and this build's own extension gives way to it
/// rather than standing beside it as a second, competing one.
#[test]
fn keeps_a_web_extension_of_an_unknown_schema() {
    let xml = with_raw_extension(r#"<webExtension schema="7"><![CDATA[{"schema":7,"neu":true}]]></webExtension>"#);
    let project = read_elamx(&xml).unwrap();
    assert_eq!(project.web_extension, None);
    assert_eq!(
        project.import_notices,
        [ImportNotice::UnknownWebExtensionSchema { schema: "7".into() }]
    );
    let kept: Vec<&str> = project.unsupported_sections.iter().map(|s| s.tag.as_str()).collect();
    assert_eq!(kept, [WEB_EXTENSION_TAG]);

    let written = write_elamx(&Project {
        web_extension: Some(full_extension()),
        ..project
    });
    assert_eq!(written.matches(WEB_EXTENSION_TAG).count(), 2, "genau ein Element: {written}");
    let again = read_elamx(&written).unwrap();
    assert_eq!(
        again.import_notices,
        [ImportNotice::UnknownWebExtensionSchema { schema: "7".into() }]
    );
    let doc = roxmltree::Document::parse(&written).unwrap();
    let text: String = doc
        .descendants()
        .find(|n| n.has_tag_name(WEB_EXTENSION_TAG))
        .unwrap()
        .text()
        .unwrap()
        .to_string();
    assert_eq!(text, r#"{"schema":7,"neu":true}"#);
}

/// Content that is not valid JSON of the schema is somebody's data all the
/// same, and must not stop the project from opening.
#[test]
fn keeps_a_web_extension_it_cannot_parse() {
    let xml = with_raw_extension(r#"<webExtension schema="1"><![CDATA[{"layer_criteria": 3}]]></webExtension>"#);
    let project = read_elamx(&xml).expect("das Projekt selbst ist lesbar");
    assert_eq!(project.web_extension, None);
    assert!(matches!(
        project.import_notices.as_slice(),
        [ImportNotice::InvalidWebExtension { .. }]
    ));
    assert!(write_elamx(&project).contains(r#"<webExtension schema="1">"#));
}

/// `with_extension.elamx` is what the Java batch was run on to show that
/// eLamX 3.x ignores the extension (see tests/golden/README.md). That proof
/// only holds while the fixture IS the reference file plus the extension, so
/// this pins it - and checks that the extension in it, the one Java saw, is
/// the one this crate reads.
#[test]
fn the_java_checked_fixture_is_the_reference_file_plus_an_extension() {
    let fixture = std::fs::read_to_string(format!("{}/with_extension.elamx", golden_dir()))
        .expect("with_extension.elamx fehlt")
        .replace("\r\n", "\n");
    let without: String = fixture
        .lines()
        .filter(|line| !line.trim_start().starts_with("<webExtension"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(without, reference_xml().replace("\r\n", "\n"));

    let with = read_elamx(&fixture).unwrap();
    let plain = read_elamx(&reference_xml()).unwrap();
    let extension = with.web_extension.clone().expect("Erweiterung gelesen");
    // Its layer-criteria entry names Puck as the primary criterion of a layer
    // the file gives max stress: exactly what a change in eLamX 3.x looks
    // like, so the reader drops it and says so (the fixture predates the
    // fingerprint check and stays as the Java batch saw it).
    assert!(extension.layer_criteria.is_empty());
    let own: Vec<_> = with.import_notices.iter().filter(|n| !plain.import_notices.contains(n)).cloned().collect();
    assert_eq!(
        own,
        [ImportNotice::StaleLayerCriteria {
            laminate: "GM-Kriterien".into(),
            layer: Some("Lage 1".into()),
            reason: StaleLayerCriteriaReason::CriterionChanged,
            extra: vec!["tsai_wu".into(), "max_stress".into()],
        }]
    );
    let with = Project { import_notices: plain.import_notices.clone(), ..with };
    // The name that would end a CDATA section and looks like eLamX's tags.
    assert_eq!(extension.studies[0].name, "<laminate><layer><material> ]]> & Co");
    assert_eq!(
        serde_json::to_value(Project { web_extension: None, ..with }).unwrap(),
        serde_json::to_value(plain).unwrap()
    );
}

// ---------------------------------------------------------------------------
// Extra failure criteria per layer (F2.1) in <webExtension>
// ---------------------------------------------------------------------------

const LAMINATE: &str = "00000000-0000-4000-8000-00000000000a";
const FIRST_LAYER: &str = "00000000-0000-4000-8000-00000000000b";
const THIRD_LAYER: &str = "00000000-0000-4000-8000-00000000002b";

/// The reference project with extra criteria on two of its layers: the first
/// (max stress in the file) and the third (Tsai-Hill).
fn with_layer_criteria() -> Project {
    let mut project = read_elamx(&reference_xml()).unwrap();
    let laminate = &mut project.laminates[0].laminate;
    assert_eq!(laminate.id, LAMINATE);
    for layer in &mut laminate.layers {
        if layer.id == FIRST_LAYER {
            layer.extra_criteria = vec!["tsai_wu".into(), "hashin".into()];
        } else if layer.id == THIRD_LAYER {
            layer.extra_criteria = vec!["puck".into()];
            layer.extra_levels = vec![0.75];
        }
    }
    project
}

fn extras_of(project: &Project, layer: &str) -> Vec<String> {
    project.laminates[0]
        .laminate
        .layers
        .iter()
        .find(|l| l.id == layer)
        .map(|l| l.extra_criteria.clone())
        .unwrap_or_default()
}

/// Web -> file -> web: the criteria come back on the layers they were on, in
/// their order; the second one stands in the layer, where eLamX 3.3 reads it,
/// the others in the extension with the primary criterion as it stands in the
/// layer's own `<criterion>`; and a second save is the same file.
#[test]
fn extra_criteria_round_trip_through_the_web_extension() {
    let xml = write_elamx(&with_layer_criteria());
    assert!(xml.contains(&format!(
        r#"{{"laminate_uuid":"{LAMINATE}","layer_uuid":"{FIRST_LAYER}","primary":"max_stress","extra":["hashin"]}}"#
    )));
    assert!(xml.contains(r#"<criterion2 level="1.0">de.elamx.laminate.addFailureCriteria.TsaiWu</criterion2>"#));
    assert!(xml.contains(r#"<criterion2 level="0.75">de.elamx.laminate.failure.Puck</criterion2>"#));
    assert!(!xml.contains(r#""primary":"tsai_hill""#));

    let back = read_elamx(&xml).unwrap();
    assert!(back.import_notices.is_empty(), "{:?}", back.import_notices);
    assert_eq!(extras_of(&back, FIRST_LAYER), ["tsai_wu", "hashin"]);
    assert_eq!(extras_of(&back, THIRD_LAYER), ["puck"]);
    // One place for them while the project is open: the layers.
    assert!(back.web_extension.as_ref().unwrap().layer_criteria.is_empty());
    assert_eq!(write_elamx(&back), xml);

    // What eLamX 3.x reads is untouched: every layer's own criterion.
    let plain = read_elamx(&reference_xml()).unwrap();
    for (a, b) in back.laminates[0].laminate.layers.iter().zip(&plain.laminates[0].laminate.layers) {
        assert_eq!(a.criterion_id, b.criterion_id);
    }
}

/// The layers are the truth: an entry a caller left in the extension is
/// replaced by what the layers say, and without extra criteria nothing is
/// written at all.
#[test]
fn the_writer_takes_the_layer_criteria_from_the_layers() {
    let stale = WebExtension {
        layer_criteria: vec![LayerCriteriaEntry {
            laminate_uuid: "weg".into(),
            layer_uuid: "weg".into(),
            primary: "puck".into(),
            extra: vec!["hashin".into()],
            levels: Vec::new(),
        }],
        ..WebExtension::new()
    };
    let without = write_elamx(&project_with(Some(stale.clone())));
    assert!(!without.contains(WEB_EXTENSION_TAG), "nur ein veralteter Eintrag: nichts zu schreiben");

    let written = write_elamx(&Project { web_extension: Some(stale), ..with_layer_criteria() });
    assert!(!written.contains(r#""laminate_uuid":"weg""#));
    assert!(written.contains(FIRST_LAYER));
}

/// eLamX 3.x keeps the element but not its meaning. When the layer's own
/// criterion was changed there, the extra criteria were chosen beside a
/// criterion that is gone, so they are dropped and the user is told.
#[test]
fn extra_criteria_are_dropped_when_the_criterion_was_changed_in_java() {
    let xml = write_elamx(&with_layer_criteria());
    // What a Java edit of the first layer's criterion leaves in the file.
    let edited = xml.replacen(
        "<criterion>de.elamx.laminate.addFailureCriteria.MaxStress</criterion>",
        "<criterion>de.elamx.laminate.addFailureCriteria.Hoffman</criterion>",
        1,
    );
    assert_ne!(edited, xml);
    let back = read_elamx(&edited).unwrap();
    assert_eq!(extras_of(&back, FIRST_LAYER), ["tsai_wu"], "eLamX knows this one and shows it");
    assert_eq!(extras_of(&back, THIRD_LAYER), ["puck"], "the untouched layer keeps its own");
    assert_eq!(
        back.import_notices,
        [ImportNotice::StaleLayerCriteria {
            laminate: "GM-Kriterien".into(),
            layer: Some("Lage 1".into()),
            reason: StaleLayerCriteriaReason::CriterionChanged,
            extra: vec!["hashin".into()],
        }]
    );
    // Saved again, the dropped entry is gone for good.
    let resaved = write_elamx(&back);
    assert!(!resaved.contains(&format!(r#""layer_uuid":"{FIRST_LAYER}""#)));
    assert!(read_elamx(&resaved).unwrap().import_notices.is_empty());
}

/// A layer deleted in eLamX 3.x takes its extra criteria with it.
#[test]
fn extra_criteria_are_dropped_when_the_layer_was_deleted() {
    let mut project = with_layer_criteria();
    let layers = &mut project.laminates[0].laminate.layers;
    layers.iter_mut().find(|l| l.id == THIRD_LAYER).unwrap().extra_criteria.push("hashin".into());
    let xml = write_elamx(&project);
    let start = xml.find(&format!(r#"<layer name="Lage 3" uuid="{THIRD_LAYER}">"#)).unwrap();
    let end = start + xml[start..].find("</layer>").unwrap() + "</layer>".len();
    let edited = format!("{}{}", &xml[..start], &xml[end..]);
    let back = read_elamx(&edited).unwrap();
    assert_eq!(extras_of(&back, FIRST_LAYER), ["tsai_wu", "hashin"]);
    assert_eq!(
        back.import_notices,
        [ImportNotice::StaleLayerCriteria {
            laminate: "GM-Kriterien".into(),
            layer: None,
            reason: StaleLayerCriteriaReason::LayerMissing,
            extra: vec!["hashin".into()],
        }]
    );
}

/// Files of web versions from before eLamX had a second criterion list all
/// extra criteria in the extension.
#[test]
fn extra_criteria_of_older_web_versions_are_read() {
    let xml = write_elamx(&with_layer_criteria());
    let old = xml.replace(r#""extra":["hashin"]"#, r#""extra":["tsai_wu","hashin"]"#);
    assert_ne!(old, xml);
    let second = r#"<criterion2 level="1.0">de.elamx.laminate.addFailureCriteria.TsaiWu</criterion2>"#;
    let back = read_elamx(&old.replace(second, "")).unwrap();
    assert_eq!(extras_of(&back, FIRST_LAYER), ["tsai_wu", "hashin"]);
    assert_eq!(back.import_notices, []);
    assert_eq!(write_elamx(&back), xml);
}

/// The levels of all criteria come back, and a file with one that eLamX
/// refuses is refused.
#[test]
fn load_levels_round_trip() {
    let mut project = with_layer_criteria();
    let layer = project.laminates[0].laminate.layers.iter_mut().find(|l| l.id == FIRST_LAYER).unwrap();
    layer.criterion_level = 0.6;
    layer.extra_levels = vec![1.5, 2.0 / 3.0];
    let expected = layer.clone();
    let xml = write_elamx(&project);
    assert!(xml.contains("<criterion_level>0.6</criterion_level>"));
    let back = read_elamx(&xml).unwrap();
    assert_eq!(*back.laminates[0].laminate.layers.iter().find(|l| l.id == FIRST_LAYER).unwrap(), expected);
    assert_eq!(write_elamx(&back), xml);
    for wrong in ["0.0", "-1.0", "10.1", "NaN", "viel"] {
        for (old, new) in [("<criterion_level>0.6", format!("<criterion_level>{wrong}")), (r#"level="1.5""#, format!(r#"level="{wrong}""#))] {
            let error = read_elamx(&xml.replace(old, &new)).unwrap_err();
            assert!(matches!(error, elamx_core::project::ReadError::NotAllowed { .. }), "{error}");
        }
    }
}

/// What the shear between the plies and the unfolding of corners need stands
/// in the file only where it is given.
#[test]
fn transverse_forces_and_opening_moments_round_trip() {
    let mut project = read_elamx(&reference_xml()).unwrap();
    let plain = write_elamx(&project);
    for tag in ["q_x", "q_y", "opening_moment", "Interlaminar", "criterion_level", "criterion2"] {
        assert!(!plain.contains(tag), "{tag}");
    }
    let calculation = project.laminates.iter_mut().flat_map(|l| &mut l.calculations).next().unwrap();
    calculation.transverse.q_y = -3.5;
    let values = &mut project.materials[0].additional_values;
    values.insert(elamx_core::model::R13.into(), 90.0);
    values.insert(elamx_core::model::R23.into(), 0.0);
    let xml = write_elamx(&project);
    assert!(!xml.contains("q_x") && xml.contains("<q_y>-3.5</q_y>"));
    assert!(xml.contains("<de.elamx.laminate.Interlaminar.r13>90.0<") && !xml.contains("Interlaminar.r23"));
    let back = read_elamx(&xml).unwrap();
    let calculation = back.laminates.iter().flat_map(|l| &l.calculations).next().unwrap();
    assert_eq!((calculation.transverse.q_x, calculation.transverse.q_y), (0.0, -3.5));
    assert_eq!(back.materials[0].additional_values[elamx_core::model::R13], 90.0);
    // A zero in a file is the same as nothing, not something unknown.
    let zero = plain.replacen("</calculation>", "<q_x>0.0</q_x></calculation>", 1);
    assert_eq!(write_elamx(&read_elamx(&zero).unwrap()), plain);
}

/// Two optimisations of the same name with transverse forces in some of their
/// load cases. The numbers have more digits than JSON always gives back.
fn with_optimization_shear() -> Project {
    use elamx_core::clt::Loads;
    use elamx_core::detail::interlaminar::TransverseForces;
    let clt = |n_x: f64, q_x: f64, q_y: f64| Constraint::Clt {
        loads: Loads { n_x, m_xy: -10.0 / 3.0, delta_t: -80.1, ..Default::default() },
        strains: Default::default(),
        use_strain: Default::default(),
        keep_hygrothermal_constant: false,
        transverse: TransverseForces { q_x, q_y },
    };
    let mut project = read_elamx(&reference_xml()).unwrap();
    let optimization = |constraints| elamx_core::project::NamedOptimization {
        name: "Optimierung ]]> 1".into(),
        optimizer: "sequential".into(),
        angle_type: 0,
        input: elamx_core::optimization::OptimizationInput {
            angles: vec![0.0, 45.0, -45.0, 90.0],
            thickness: 0.125,
            material_id: project.materials[0].id.clone(),
            criterion_id: "puck".into(),
            constraints,
            symmetric: true,
            ..Default::default()
        },
        unknown: Default::default(),
    };
    let deformation = Constraint::Deformation { input: DeformationInput::default() };
    project.optimizations = vec![
        optimization(vec![clt(100.0 / 3.0, 0.0, 0.0), clt(100.0 / 3.0, 12.5, 0.0)]),
        optimization(vec![deformation, clt(100.0 / 3.0, -2.5, 3.5), clt(200.0, 7.0, 0.0)]),
    ];
    project
}

fn optimization_shear(project: &Project) -> Vec<Vec<[f64; 2]>> {
    let forces = |c: &Constraint| match c {
        Constraint::Clt { transverse, .. } => Some([transverse.q_x, transverse.q_y]),
        _ => None,
    };
    project.optimizations.iter().map(|o| o.input.constraints.iter().filter_map(forces).collect()).collect()
}

fn stale_shear(project: &Project) -> Vec<ImportNotice> {
    let stale = |n: &&ImportNotice| matches!(n, ImportNotice::StaleOptimizationShear { .. });
    project.import_notices.iter().filter(stale).cloned().collect()
}

/// eLamX does not know transverse forces in an optimisation and deletes them
/// there, so they stand in the web extension, which it gives back.
#[test]
fn the_transverse_forces_of_an_optimisation_survive_elamx() {
    let project = with_optimization_shear();
    let expected = vec![vec![[0.0, 0.0], [12.5, 0.0]], vec![[-2.5, 3.5], [7.0, 0.0]]];
    assert_eq!(optimization_shear(&project), expected);
    let xml = write_elamx(&project);
    assert!(!xml.contains("<q_x>") && xml.contains("<elamx version=\"1\""));
    // What eLamX 3.4 and 3.2 made of this very file.
    for (version, saved) in [
        ("3.4", include_str!("golden/java/optimization_shear_3_4.elamx")),
        ("3.2", include_str!("golden/java/optimization_shear_3_2.elamx")),
        ("web", &xml),
    ] {
        let back = read_elamx(saved).unwrap();
        assert_eq!(optimization_shear(&back), expected, "{version}");
        assert_eq!(stale_shear(&back), [], "{version}");
        // One place while the project is open, and the same file again.
        assert!(back.web_extension.as_ref().unwrap().optimization_shear.is_empty());
        assert_eq!(optimization_shear(&read_elamx(&write_elamx(&back)).unwrap()), expected, "{version}");
    }
}

/// Writes the project for eLamX to open and save, see golden/README.md.
#[test]
#[ignore]
fn write_optimization_shear_for_java() {
    std::fs::write(std::env::var("ELAMX_WRITE_TO").unwrap(), write_elamx(&with_optimization_shear())).unwrap();
}

/// Files that have the forces in the optimisation itself are read; a file with
/// a newer web extension, which stays as it is, keeps them there.
#[test]
fn transverse_forces_inside_an_optimisation_are_read() {
    let mut project = with_optimization_shear();
    let expected = optimization_shear(&project);
    project.unsupported_sections.push(elamx_core::project::RawElement {
        tag: WEB_EXTENSION_TAG.into(),
        xml: format!("<{WEB_EXTENSION_TAG} schema=\"99\"/>"),
    });
    let xml = write_elamx(&project);
    assert_eq!(xml.matches("<q_x>").count(), 3);
    assert_eq!(optimization_shear(&read_elamx(&xml).unwrap()), expected);
}

/// Loads changed or an optimisation deleted in eLamX: the forces do not move
/// to a load case they were not given for.
#[test]
fn transverse_forces_of_changed_load_cases_are_dropped_with_a_notice() {
    let xml = write_elamx(&with_optimization_shear());
    let at = xml.find("<optimizations>").unwrap();
    let edited = xml[at..].replacen("<n_x>200.0</n_x>", "<n_x>201.0</n_x>", 1);
    let changed = read_elamx(&format!("{}{edited}", &xml[..at])).unwrap();
    assert_eq!(optimization_shear(&changed)[1], [[-2.5, 3.5], [0.0, 0.0]]);
    let notice = ImportNotice::StaleOptimizationShear { optimization: "Optimierung ]]> 1".into(), q_x: 7.0, q_y: 0.0 };
    assert_eq!(stale_shear(&changed), [notice]);

    // The first one deleted: only the load case with loads of its own is
    // certain to be the one the forces were given for.
    let start = xml.find("<optimization ").unwrap();
    let end = xml.find("</optimization>").unwrap() + "</optimization>".len();
    let deleted = read_elamx(&format!("{}{}", &xml[..start], &xml[end..])).unwrap();
    assert_eq!(stale_shear(&deleted).len(), 2);
    assert_eq!(optimization_shear(&deleted), [[[0.0, 0.0], [7.0, 0.0]]]);
}

/// A criterion id a newer build wrote is dropped on its own; the layer keeps
/// the criteria this build knows.
#[test]
fn an_unknown_extra_criterion_is_dropped_and_reported() {
    let xml = write_elamx(&with_layer_criteria()).replacen(r#""extra":["hashin"]"#, r#""extra":["hashin","larc05"]"#, 1);
    let back = read_elamx(&xml).unwrap();
    assert_eq!(extras_of(&back, FIRST_LAYER), ["tsai_wu", "hashin"]);
    assert_eq!(
        back.import_notices,
        [ImportNotice::UnknownLayerCriterion {
            laminate: "GM-Kriterien".into(),
            layer: "Lage 1".into(),
            criterion: "larc05".into(),
        }]
    );
}

/// A template of a later version - a field this build does not know, a
/// missing one - still reads: unknown fields are dropped, missing ones take
/// their defaults, and the rest of the extension is not lost over it.
#[test]
fn report_template_reads_with_defaults_and_unknown_fields() {
    let template: ReportTemplate =
        serde_json::from_value(json!({"name": "Kurz", "sections": ["materials"], "logo": "firma.png"})).unwrap();
    assert_eq!(template.name, "Kurz");
    assert_eq!(template.sections, vec!["materials".to_string()]);
    assert_eq!(template.load_cases, "active");
    assert_eq!(template.detail, "results");
    assert_eq!(template.paper, "a4");
    assert!(!template.signature);
}

/// A study written by a later version - a kind, an option or a field this
/// build does not know - still reads, and the rest of the extension with it.
/// The web version shows such a study as one it cannot interpret and writes
/// it back as it was.
#[test]
fn studies_read_with_defaults_and_unknown_fields() {
    let extension: WebExtension = serde_json::from_value(json!({
        "schema": 1,
        "studies": [
            {"id": "a", "name": "Neu", "kind": "monte_carlo", "samples": 1000},
            {"id": "b", "kind": "sweep", "sweep": {"laminate_uuid": "lam", "x": {"kind": "angle", "curvature": 2}}},
            {"id": "c", "kind": "matrix", "matrix": {}}
        ],
        "comparison": {"variants": [{"snapshot_id": "snap"}]}
    }))
    .unwrap();
    assert_eq!(extension.studies.len(), 3);
    assert_eq!(extension.studies[0].kind, "monte_carlo");
    assert_eq!(extension.studies[0].name, "Neu");
    let sweep = extension.studies[1].sweep.as_ref().unwrap();
    assert_eq!(sweep.x.kind, "angle");
    assert_eq!(sweep.x.steps, 19);
    assert_eq!(sweep.outputs, vec!["min_rf".to_string()]);
    assert_eq!(sweep.plies, 16);
    let matrix = extension.studies[2].matrix.as_ref().unwrap();
    assert_eq!(matrix.columns, "load_case");
    assert_eq!(matrix.output, "min_rf");
    let variant = &extension.comparison.as_ref().unwrap().variants[0];
    assert_eq!(variant.snapshot_id.as_deref(), Some("snap"));
    assert_eq!(variant.laminate_uuid, "");
}

/// A comparison column written before snapshots existed has no
/// `snapshot_id`, and writing one back without a snapshot adds none - files
/// of the earlier builds stay byte-identical through this one.
#[test]
fn a_laminate_column_has_no_snapshot_id_in_the_file() {
    let variant: ComparisonVariant =
        serde_json::from_value(json!({"laminate_uuid": "l", "load_case_index": 2, "load_case_name": "LF"})).unwrap();
    assert_eq!(variant.snapshot_id, None);
    let written = serde_json::to_value(&variant).unwrap();
    assert!(written.get("snapshot_id").is_none());
}

/// A snapshot survives a save by eLamX 3.x: a file with studies and a
/// snapshot, saved again by the desktop's rules (the extension untouched),
/// reads back to the same extension. Here the "desktop save" is the reader
/// and writer of this crate, which the batch comparison ties to Java's.
#[test]
fn studies_and_snapshots_survive_a_second_round_trip() {
    let xml = write_elamx(&project_with(Some(full_extension())));
    let once = read_elamx(&xml).unwrap();
    let twice = read_elamx(&write_elamx(&once)).unwrap();
    assert_eq!(twice.web_extension, Some(full_extension()));
    assert_eq!(twice.web_extension.unwrap().snapshots[0].laminate.layers.len(), once.laminates[0].laminate.layers.len());
}


// ---------------------------------------------------------------------------
// Sandwich
// ---------------------------------------------------------------------------

/// Written by eLamX: golden/modules/ModulesGolden.java calls its own hook.
const JAVA_SANDWICH: &str = include_str!("golden/modules/sandwich.elamx");

/// What the generator set.
fn java_sandwiches() -> Vec<NamedSandwich> {
    let mut input = SandwichInput {
        structure: SandwichStructure::Bending,
        mesh: SandwichMesh::Fine,
        edges: [EdgeSupport::Free, EdgeSupport::Simple, EdgeSupport::Clamped, EdgeSupport::Free],
        ..Default::default()
    };
    // Every number different, so that none can be mistaken for another
    for (i, value) in SANDWICH_VALUES.iter().enumerate() {
        (value.set)(&mut input, 1.5 + i as f64);
    }
    input.nx = -1.25e-10;
    let first = NamedSandwich {
        name: "Prüfkörper <1> & \"2\"".into(),
        input: SandwichPanel {
            upper_laminate: Some("lam-1".into()),
            lower_laminate: Some("lam-2".into()),
            mirrored: false,
            values: input,
        },
        unknown: Default::default(),
    };
    let empty = SandwichPanel { upper_laminate: None, lower_laminate: None, mirrored: true, values: Default::default() };
    let second = NamedSandwich { name: "leer".into(), input: empty, unknown: Default::default() };
    vec![first, second]
}

#[test]
fn reads_the_sandwiches_elamx_wrote() {
    let project = read_elamx(JAVA_SANDWICH).unwrap();
    assert_eq!(project.sandwiches, java_sandwiches());
    assert!(project.import_notices.is_empty() && project.unsupported_sections.is_empty());
}

/// The same elements in the same order with the same content as in eLamX's file.
#[test]
fn writes_sandwiches_as_elamx_does() {
    let content = |xml: &str| -> Vec<(String, String)> {
        let doc = roxmltree::Document::parse(xml).unwrap();
        let list = doc.descendants().find(|n| n.has_tag_name("sandwiches")).unwrap();
        list.descendants()
            .filter(|n| n.is_element())
            .map(|n| {
                let text = n.text().unwrap_or_default().trim();
                // 1.0E-10 and 0.0000000001 are the same number
                let text = text.parse::<f64>().map_or(text.to_string(), |v| v.to_string());
                (n.tag_name().name().to_string() + n.attribute("name").unwrap_or_default(), text)
            })
            .collect()
    };
    let written = write_elamx(&Project { sandwiches: java_sandwiches(), ..read_elamx(&reference_xml()).unwrap() });
    assert_eq!(content(&written), content(JAVA_SANDWICH));
    assert_eq!(read_elamx(&written).unwrap().sandwiches, java_sandwiches());
}

#[test]
fn a_project_without_a_sandwich_has_no_such_section() {
    assert!(!write_elamx(&read_elamx(&reference_xml()).unwrap()).contains("sandwich"));
}

/// What is missing takes its default; what is wrong stays in the file and is
/// reported, and costs only itself.
#[test]
fn unreadable_sandwiches_stay_in_the_file() {
    let item = |name: &str, structure: &str, edges: &str, more: &str| {
        format!("<sandwich name=\"{name}\"><structure>{structure}</structure><mesh>FINE</mesh><edges>{edges}</edges>{more}</sandwich>")
    };
    let good = "SIMPLE SIMPLE SIMPLE SIMPLE";
    let items = [
        item("good", "PLATE", good, "<length>400</length><unknown>1</unknown>"),
        item("shape", "SHELL", good, ""),
        item("three", "PLATE", "FREE FREE FREE", ""),
        item("negative", "PLATE", good, "<length>-1.0</length>"),
        item("infinite", "PLATE", good, "<nx>Infinity</nx>"),
        item("text", "PLATE", good, "<nx>viel</nx>"),
        "<sandwich name=\"empty\"/>".to_string(),
        "<panel name=\"later\"/>".to_string(),
    ];
    let xml = format!("<elamx version=\"1\"><laminates/><materials/><sandwiches>{}</sandwiches></elamx>", items.concat());
    let project = read_elamx(&xml).unwrap();
    let expected = SandwichInput { length: 400.0, mesh: SandwichMesh::Fine, ..Default::default() };
    assert_eq!(project.sandwiches.len(), 1);
    assert_eq!(project.sandwiches[0].input.values, expected);
    assert!(project.sandwiches[0].input.mirrored);
    let notice = |name: &str, field: &str| ImportNotice::UnreadableSandwich { name: name.into(), field: field.into() };
    assert_eq!(
        project.import_notices,
        [
            notice("shape", "structure"),
            notice("three", "edges"),
            notice("negative", "length"),
            notice("infinite", "nx"),
            notice("text", "nx"),
            notice("empty", "structure"),
            notice("later", "panel"),
            ImportNotice::KeptElement { parent: "sandwich".into(), element: "unknown".into() },
        ]
    );
    let written = write_elamx(&project);
    let again = read_elamx(&written).unwrap();
    assert_eq!((&again.sandwiches, &again.import_notices), (&project.sandwiches, &project.import_notices));
    assert_eq!(write_elamx(&again), written);
}

// ---- the version of the file ----

/// The version a file is written with.
fn version_of(xml: &str) -> &str {
    xml.split("<elamx version=\"").nth(1).unwrap().split('"').next().unwrap()
}

fn with_criterion(xml: &str) -> String {
    xml.replace("CRITERION", "de.elamx.laminate.failure.Puck").replace("<materials>", "<materials>\n")
}

/// A file eLamX 3.3 would misread or damage is a 2, and it refuses that; every
/// other one stays readable there. Decided at each save, not by what was read.
#[test]
fn only_what_older_versions_get_wrong_is_version_2() {
    let layer = |extra: &str| MINIMAL.replace("</layer>", &format!("{extra}</layer>"));
    let module = |extra: &str| MINIMAL.replace("</laminate>", &format!("{extra}</laminate>"));
    let project = |extra: &str| MINIMAL.replace("</materials>", &format!("</materials>{extra}"));
    let two = [
        layer("<criterion_level>0.6667</criterion_level>"),
        layer("<criterion2 level=\"1.0\">de.elamx.laminate.failure.Puck</criterion2>"),
        // Not understood here either, but it would be lost there all the same.
        module("<tube name=\"T\"><tube_pressure>1.0</tube_pressure><tube_radius>50.0</tube_radius><tube_radiustype>2</tube_radiustype><axial_force>10.0</axial_force></tube>"),
        module("<fremd><laminate><profile/></laminate></fremd>"),
    ];
    for xml in two {
        let read = read_elamx(&with_criterion(&xml)).unwrap();
        assert_eq!(read.version, "1");
        assert_eq!(version_of(&write_elamx(&read)), "2", "{xml}");
    }
    let one = [
        MINIMAL.to_string(),
        layer("<criterion_level>1.0</criterion_level>"),
        module("<fremd><profile/><q_x>1.0</q_x></fremd>"),
        project("<coupontests><coupontest name=\"T\" unit=\"MPa\" modifiedcv=\"false\">1 2 3</coupontest></coupontests>"),
        MINIMAL.replace("name=\"M\"", "name=\"&lt;laminate>&lt;tube>\""),
        with_criterion(MINIMAL).replace("<elamx version=\"1\">", "<elamx version=\"2\">"),
    ];
    for xml in one {
        assert_eq!(version_of(&write_elamx(&read_elamx(&with_criterion(&xml)).unwrap())), "1", "{xml}");
    }
}

/// What only the web version has is in its own element, which eLamX 3.3 hands
/// back as it came: a third criterion is no reason, the second is.
#[test]
fn the_web_extension_does_not_make_a_file_version_2() {
    let mut project = read_elamx(include_str!("golden/with_extension.elamx")).unwrap();
    for layer in project.laminates.iter_mut().flat_map(|l| &mut l.laminate.layers) {
        layer.extra_criteria.clear();
    }
    let xml = write_elamx(&project);
    assert!(xml.contains("<webExtension"));
    assert_eq!(version_of(&xml), "1");
    project.laminates[0].laminate.layers[0].extra_criteria = vec!["hashin".into()];
    assert_eq!(version_of(&write_elamx(&project)), "2");
}

#[test]
fn the_version_of_a_file_is_read_as_elamx_does() {
    let with = |version: &str| read_elamx(&with_criterion(MINIMAL).replace(" version=\"1\"", version));
    for (attribute, version) in [("", "1"), (" version=\"\"", "1"), (" version=\"1\"", "1"), (" version=\"2\"", "2"), (" version=\"2.0\"", "2")] {
        assert_eq!(with(attribute).unwrap().version, version, "{attribute}");
    }
    for (attribute, newer) in [("3", "3"), ("3.0", "3"), ("2.5", "2.5"), ("17", "17")] {
        let refused = with(&format!(" version=\"{attribute}\"")).unwrap_err();
        assert_eq!(refused, ReadError::NewerVersion { version: newer.into() });
    }
    assert!(matches!(with(" version=\"zwei\""), Err(ReadError::NotANumber { .. })));
}
