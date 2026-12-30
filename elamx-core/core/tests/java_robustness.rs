//! What the robustness check of eLamX found before 3.3.0, with its numbers:
//! holes, spring-in, pressure vessels, decks and project files.

use elamx_core::clt::pressure_vessel::{self, PressureVesselError, PressureVesselInput, RadiusType};
use elamx_core::clt::{alpha_global, CltLaminate, Loads, Strains};
use elamx_core::cutout::{self, CutoutGeometry, CutoutInput};
use elamx_core::export::{export, ExportOptions, ExportTarget, LsDynaCard, NastranFormat};
use elamx_core::failure::{default_criterion_registry, MAX_STRESS_ID};
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::project::{read_elamx, write_elamx, NamedCalculation};
use elamx_core::spring_in::{self, SpringInInput, SpringInModel};
use std::collections::HashMap;

fn cfrp() -> Material {
    let mut m = Material::new("m", "CFK", 141_000.0, 9_340.0, 0.35, 4_500.0, 1.7e-9);
    m.alpha_t_nor = 3.0e-5;
    m.r_par_ten = 1500.0;
    m.r_par_com = 900.0;
    m.r_nor_ten = 41.0;
    m.r_nor_com = 186.0;
    m.r_shear = 83.0;
    m
}

fn stack(material: Material, thickness: f64) -> (Laminate, HashMap<String, Material>) {
    let mut laminate = Laminate::new("l", "Laminat");
    let mut layer = Layer::new("a", "Lage", "m", 0.0, thickness);
    layer.criterion_id = Some(MAX_STRESS_ID.to_string());
    laminate.layers.push(layer);
    (laminate, HashMap::from([("m".to_string(), material)]))
}

fn plate(thickness: f64) -> CltLaminate {
    let (laminate, materials) = stack(cfrp(), thickness);
    CltLaminate::new(&laminate, &materials).unwrap()
}

/// Finding 12.
#[test]
fn a_hole_without_a_radius_or_a_load_that_is_none_is_refused() {
    let input = CutoutInput { n_x: 1.0, ..Default::default() };
    for a in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        let input = CutoutInput { geometry: CutoutGeometry::Circular { a }, ..input };
        assert!(cutout::calculate(&plate(0.125), &input).is_err(), "{a}");
    }
    for n_x in [f64::NAN, f64::INFINITY] {
        assert!(cutout::calculate(&plate(0.125), &CutoutInput { n_x, ..input }).is_err());
    }
}

/// Finding 13.
#[test]
fn a_thickness_that_shrinks_to_nothing_has_no_spring_in() {
    let lam = plate(0.125);
    let input = |alphat_thick, hardening_temp, model| SpringInInput {
        alphat_thick,
        hardening_temp,
        model,
        ..Default::default()
    };
    let simple = SpringInModel::SimpleRadford;
    let result = spring_in::calculate(&lam, &input(4.0e-5, 175.0, simple)).unwrap();
    let expected = 90.0 * ((1.0 - 150.0 * alpha_global(&lam)[0]) / (1.0 - 150.0 * 4.0e-5) - 1.0);
    assert!((result.delta_angle - expected).abs() < 1e-12);

    // 0.0078125 * 128 is exactly one; beyond it the sign turned.
    for alpha in [0.0078125, 0.01, 1.0e300] {
        assert!(spring_in::calculate(&lam, &input(alpha, 153.0, simple)).is_err(), "{alpha}");
    }
    for eps_thickness in [-1.0, -2.0] {
        let model = SpringInModel::EnhancedRadford { eps_circumferential: 0.0, eps_thickness };
        assert!(spring_in::calculate(&lam, &input(4.0e-5, 175.0, model)).is_err(), "{eps_thickness}");
    }
}

/// Finding 14: a wall thicker than the radius turns the load around.
#[test]
fn a_vessel_needs_an_inner_radius() {
    let solve = |thickness, radius, radius_type, pressure| {
        let (laminate, materials) = stack(cfrp(), thickness);
        let lam = CltLaminate::new(&laminate, &materials).unwrap();
        let input = PressureVesselInput { pressure, radius, radius_type, ..Default::default() };
        pressure_vessel::calculate(&lam, &materials, &default_criterion_registry(), &input)
    };
    for (thickness, radius, kind) in [
        (9.9, 10.0, RadiusType::Outer),
        (19.9, 10.0, RadiusType::Mean),
        (100.0, 10.0, RadiusType::Inner),
    ] {
        solve(thickness, radius, kind, 1.0).unwrap_or_else(|e| panic!("{thickness} {kind:?}: {e}"));
    }
    for (thickness, radius, kind) in [
        (10.1, 10.0, RadiusType::Outer),
        (20.1, 10.0, RadiusType::Mean),
        (1.0, -0.4, RadiusType::Inner),
        (1.0, -1.0, RadiusType::Inner),
        (1.0, 0.0, RadiusType::Inner),
        (1.0, f64::INFINITY, RadiusType::Mean),
    ] {
        let error = solve(thickness, radius, kind, 1.0).map(|r| r.loads);
        assert!(
            matches!(error, Err(PressureVesselError::NonPositiveRadius(_))),
            "{thickness} {kind:?}: {error:?}"
        );
    }
    assert!(solve(1.0, 10.0, RadiusType::Mean, f64::NAN).is_err());
}

fn deck(material: Material, target: ExportTarget) -> String {
    let (laminate, materials) = stack(material, 0.125);
    let options = ExportOptions { hygrothermal: true, ..Default::default() };
    export(&laminate, &materials, target, options).unwrap()
}

/// Finding 18, in both formats with eight characters.
#[test]
fn short_nastran_fields_keep_four_digits() {
    let mut m = cfrp();
    m.e_par = 4.512_345_67e9;
    m.alpha_t_par = -1.250_1e-6;
    m.alpha_t_nor = -1.25e-6;
    for format in [NastranFormat::Small, NastranFormat::Free] {
        let text = deck(m.clone(), ExportTarget::Nastran { format });
        for field in ["4.5123+9", "-1.250-6", "-1.25E-6"] {
            assert!(text.contains(field), "{field} fehlt in\n{text}");
        }
    }
}

/// Finding 19.
#[test]
fn a_negative_poissons_ratio_keeps_the_columns_of_ls_dyna() {
    let m = Material::new("m", "CFK", 100_000.0, 50_000.0, -0.25, 4_500.0, 1.7e-9);
    for card in [LsDynaCard::Mat22, LsDynaCard::Mat54, LsDynaCard::Mat58] {
        let text = deck(m.clone(), ExportTarget::LsDyna { card, mass: 1.0, length: 1.0, time: 1.0 });
        let lines: Vec<&str> = text.lines().collect();
        let heading = lines.iter().position(|l| l.contains("PRBA")).unwrap();
        // The heading is right-aligned like the field below it.
        let end = lines[heading].find("PRBA").unwrap() + 4;
        let field = lines[heading + 1].get(end - 10..end).unwrap();
        assert_eq!(field.trim().parse::<f64>().unwrap(), -0.125, "{card:?}: {:?}", lines[heading + 1]);
        assert_eq!(lines[heading + 1].len() % 10, 0, "{card:?}");
    }
}

/// Finding 22.
#[test]
fn a_project_file_never_says_nan() {
    let calculation = NamedCalculation {
        name: "ohne Lösung".into(),
        loads: Loads { n_x: 1.0, m_y: f64::NAN, ..Default::default() },
        strains: Strains { kappa_x: f64::NAN, ..Default::default() },
        use_strain: [false; 6],
        keep_hygrothermal_constant: false,
        transverse: Default::default(),
        unknown: Default::default(),
    };
    let mut project = read_elamx(
        "<elamx><laminates><laminate uuid=\"l\" name=\"L\"/></laminates><materials/></elamx>",
    )
    .unwrap();
    project.laminates[0].calculations.push(calculation);
    let xml = write_elamx(&project);
    assert!(!xml.contains("NaN"));
    let read = read_elamx(&xml).unwrap();
    assert_eq!(read.laminates[0].calculations[0].loads.m_y, 0.0);
    assert_eq!(read.laminates[0].calculations[0].loads.n_x, 1.0);
}
