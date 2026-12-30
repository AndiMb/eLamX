//! Check values of the specification and of eLamX's `CouponEvaluationTest`
//! and `PlyThicknessTest`.

use super::coupon::*;
use super::ply_thickness::{self, PlyContent, PlyThicknessInput};
use super::{DetailError, DetailNote};
use crate::model::Material;
use crate::project::{read_elamx, write_elamx, NamedCouponTest, Project};

const SHEAR: &str = "137.4438 139.5395 150.89 141.4474 141.8203 151.8821 143.9245 132.9732 136.6419 138.1723 148.7668 143.283 \
                     143.5429 141.7023 137.4732 152.338 144.1589 128.5218";

fn series(values: &str, modified_cv: bool) -> CouponResult {
    evaluate(&input(values, modified_cv)).unwrap()
}

fn input(values: &str, modified_cv: bool) -> CouponInput {
    CouponInput { values: values.into(), modified_cv, ..Default::default() }
}

fn near(value: f64, expected: f64, tolerance: f64) {
    assert!((value - expected).abs() <= tolerance, "{value} statt {expected}");
}

#[test]
fn the_series_of_the_specification() {
    let r = series(SHEAR, false);
    near(r.mean, 141.917883333, 1e-8);
    near(r.deviation, 6.39787817, 1e-8);
    near(r.b_basis.unwrap(), 129.289783143, 1e-8);
    near(r.a_basis.unwrap(), 120.354909894, 1e-8);
    near(r.significance.unwrap(), 0.464813180, 1e-9);
    assert_eq!(r.notes, [DetailNote::OneBatch]);
    let r = series(SHEAR, true);
    near(r.used_cv, 0.0625407751, 1e-10);
    near(r.b_basis.unwrap(), 124.399160677, 1e-8);
    near(r.a_basis.unwrap(), 112.003981351, 1e-8);
}

#[test]
fn tolerance_factors_of_the_tables() {
    for (n, k_b, k_a) in [
        (3, 6.155281, 10.55273), (5, 3.406633, 5.741085), (6, 3.006257, 5.061989), (10, 2.35464, 3.981118),
        (18, 1.973795, 3.370332), (30, 1.777329, 3.063901), (55, 1.625842, 2.832604), (100, 1.526749, 2.683958),
    ] {
        near(tolerance_factor(n, 1.2815515655446004), k_b, 1e-5);
        near(tolerance_factor(n, 2.3263478740408408), k_a, 1e-5);
    }
    near(cumulative(-3.0) / 0.0013498980316300957, 1.0, 1e-13);
    near(cumulative(-10.0) / 7.61985302416047e-24, 1.0, 1e-13);
}

#[test]
fn lists_are_read_or_refused_never_guessed() {
    for text in ["137.4 139.5 1000", "137,4\t139,5\n1e3", "137,4; 139,5; 1000;", "137.4, 139.5, 1000", " +137.4\u{a0}139.5\r\n1.E3,"] {
        assert_eq!(parse(text, None).unwrap(), [137.4, 139.5, 1000.0], "{text}");
    }
    for text in ["1.234,5", "137.4,139.5", "1,2,3", "abc", "NaN", "137.4 MPa", "0x10", ".", "1e", "٣"] {
        assert!(matches!(parse(text, None), Err(DetailError::NotANumber { .. })), "{text}");
    }
    for text in ["0", "-5", "1e999"] {
        assert_eq!(parse(text, None), Err(DetailError::NotPositive { text: text.into() }));
    }
    assert_eq!(evaluate(&input("100 110", false)), Err(DetailError::TooFew { minimum: 3 }));
    for text in ["1e200 2e200 3e200", "1e-200 2e-200 3e-200"] {
        assert_eq!(evaluate(&input(text, false)), Err(DetailError::Magnitude));
    }
}

#[test]
fn a_thousands_separator_is_not_taken_for_a_decimal_sign() {
    use DecimalSign::{Comma, Point};
    for (own, own_sign, other) in [(Comma, ",", "."), (Point, ".", ",")] {
        for text in ["1#000", "4#800 5#100 4#950", "950 1#050 1100", "137#412;139#503"] {
            let typed = text.replace('#', other);
            let first = typed.split([' ', ';']).find(|part| part.contains(other)).unwrap().to_string();
            assert_eq!(parse(&typed, Some(own)), Err(DetailError::Ambiguous { text: first }), "{typed}");
            assert!(parse(&typed, None).is_err(), "{typed}");
            // The sign of the reader's own language is not in doubt.
            assert!(parse(&text.replace('#', own_sign), Some(own)).is_ok(), "{text}");
        }
        // Another value of the list shows that it is a decimal sign.
        for (text, values) in [
            ("137#412 139#5", [137.412, 139.5]), ("0#125 1#250", [0.125, 1.25]), ("1234#567 1#000", [1234.567, 1.0]), ("1#000 1#5e1", [1.0, 15.0]),
        ] {
            for decimal in [None, Some(own)] {
                assert_eq!(parse(&text.replace('#', other), decimal).unwrap(), values, "{text}");
            }
        }
    }
    // One sign says nothing about the other.
    assert!(parse("4.800 5,1", Some(Comma)).is_err());
}

fn through_a_file(values: &str, decimal: Option<DecimalSign>) -> (String, CouponInput) {
    let test = NamedCouponTest { name: "t".into(), input: CouponInput { decimal, ..input(values, false) }, unknown: Default::default() };
    let xml = write_elamx(&Project { coupon_tests: vec![test], ..Default::default() });
    let read = read_elamx(&xml).unwrap();
    assert_eq!(write_elamx(&read), xml);
    (xml, read.coupon_tests[0].input.clone())
}

#[test]
fn a_file_has_points_and_marks_what_cannot_be_read() {
    let (xml, read) = through_a_file("137,412 139,503 1,234 1,234e-9 1e10", Some(DecimalSign::Comma));
    assert!(xml.contains("<values>137.412 139.503 1.234 1.234E-9 1.0E10</values>") && !xml.contains("astyped"), "{xml}");
    // A zero more, and the list stays readable while it is edited.
    assert_eq!(read.values, "137.4120 139.5030 1.2340 1.234E-9 1.0E10");
    for decimal in [None, Some(DecimalSign::Comma), Some(DecimalSign::Point)] {
        assert_eq!(parse(&read.values, decimal).unwrap(), [137.412, 139.503, 1.234, 1.234e-9, 1e10]);
    }
    for (typed, decimal) in [("4.812 5.133 4.950", DecimalSign::Comma), ("4,812 5,133 4,950", DecimalSign::Point), ("1,234 x", DecimalSign::Comma)] {
        let (xml, read) = through_a_file(typed, Some(decimal));
        assert!(xml.contains(&format!("modifiedcv=\"false\" astyped=\"true\">\n            <values>{typed}</values>")), "{xml}");
        assert_eq!(read.values, typed);
        assert!(evaluate(&read).is_err(), "{typed}");
    }
    // The mark goes with its reason, here a list another program marked for nothing.
    let xml = through_a_file("4.5 5.5 6.5", None).0.replace("modifiedcv", "astyped=\"true\" modifiedcv");
    let read = read_elamx(&xml).unwrap();
    assert_eq!(read.coupon_tests[0].input.values, "4.5 5.5 6.5");
    assert!(!write_elamx(&read).contains("astyped"));
}

#[test]
fn series_without_a_basis_say_so() {
    let r = series("0.1 0.1 0.1 0.1 0.1 0.1", false);
    assert_eq!((r.a_basis, r.b_basis, r.significance, r.deviation), (None, None, None, 0.0));
    assert!(r.notes.contains(&DetailNote::EqualValues));
    let r = series("0.1 0.1 0.1 0.1 0.1 0.1", true);
    assert!(r.b_basis.unwrap() > 0.0 && r.notes.contains(&DetailNote::EqualValuesModified));
    let r = series("50 110 170", false);
    assert!(r.b_basis.unwrap() < 0.0 && r.notes.contains(&DetailNote::BasisNotPositive));
    near(series("100 110 120", false).a_basis.unwrap(), 4.4727, 1e-4);
}

fn material() -> Material {
    Material::new("m", "CFRP", 141000.0, 9340.0, 0.35, 4500.0, 1.7e-9)
}

fn take(strength: &str, basis: StrengthBasis, factor: f64) -> TakeOver {
    TakeOver { strength: strength.into(), basis, factor, test_name: "Series; 1".into(), id: "n".into(), name: "N".into() }
}

#[test]
fn a_strength_is_taken_over_with_its_origin() {
    let mut ksi = input("20 21 22 20.5 21.5 20.7", true);
    ksi.unit = "ksi".into();
    let result = evaluate(&ksi).unwrap();
    let first = take_over(&ksi, &material(), &take("r13", StrengthBasis::A, 0.5)).unwrap();
    let r13 = first.strength("r13").unwrap();
    near(r13, result.a_basis.unwrap() * 6.894757293168361 * 0.5, 1e-12);
    let second = take_over(&input(SHEAR, false), &first, &take("r_shear", StrengthBasis::Mean, 1.0)).unwrap();
    let texts: Vec<_> = second.origins.iter().map(|o| (o.strength.as_str(), o.source.as_str(), o.basis.as_str())).collect();
    let six = format!("{:.4}", result.a_basis.unwrap());
    let origin = format!("Series, 1, A {six} ksi x 0.5, n = 6, modified CV");
    assert_eq!(texts, [("r13", origin.as_str(), "A x 0.5"), ("r_shear", "Series, 1, mean 141.918 MPa x 1.0, n = 18", "mean")]);

    // Through the file and back, and no longer once the strength is changed.
    let mut project = Project { materials: vec![second.clone()], ..Default::default() };
    let xml = write_elamx(&project);
    assert!(xml.contains("basis=\"de.elamx.laminate.Interlaminar.r13: A x 0.5; RShear: mean\""), "{xml}");
    let read = read_elamx(&xml).unwrap();
    assert_eq!(read.materials[0].origins, second.origins);
    // The notices are of the parameters of criteria this material lacks.
    assert!(read.unknown.is_empty());
    project = read;
    project.materials[0].set_r_shear(100.0);
    let xml = write_elamx(&project);
    assert!(xml.contains("basis=\"de.elamx.laminate.Interlaminar.r13: A x 0.5\"") && !xml.contains("RShear: "), "{xml}");
}

#[test]
fn what_cannot_be_taken_over_is_refused() {
    let error = |values: &str, unit: &str, take: TakeOver| {
        let input = CouponInput { values: values.into(), unit: unit.into(), ..Default::default() };
        take_over(&input, &material(), &take).unwrap_err()
    };
    let b = StrengthBasis::B;
    assert_eq!(error(SHEAR, "N", take("r13", b, 1.0)), DetailError::Unit { unit: "N".into() });
    assert_eq!(error("1 1 1", "MPa", take("r13", b, 1.0)), DetailError::NoBasis);
    assert_eq!(error("50 110 170", "MPa", take("r13", b, 1.0)), DetailError::BasisNotPositive);
    for factor in [0.0, 1.1, f64::NAN] {
        assert_eq!(error(SHEAR, "MPa", take("r13", b, factor)), DetailError::Value { field: "factor".into() });
    }
    assert_eq!(error(SHEAR, "MPa", take("g", b, 1.0)), DetailError::Value { field: "strength".into() });
}

#[test]
fn an_unreadable_list_stays_in_the_file() {
    let test = |values: &str| NamedCouponTest { name: "a<b".into(), input: input(values, true), unknown: Default::default() };
    let project = Project { coupon_tests: vec![test("1,5; 2"), test("1.234,5 & x")], ..Default::default() };
    let read = read_elamx(&write_elamx(&project)).unwrap();
    let values: Vec<_> = read.coupon_tests.iter().map(|t| t.input.values.as_str()).collect();
    assert_eq!(values, ["1.5 2.0", "1.234,5 & x"]);
    assert_eq!(read.coupon_tests[1].name, "a<b");
    assert!(!write_elamx(&Project::default()).contains("coupontest"));
}

#[test]
fn plies_of_the_data_sheets() {
    let ply = |weight, content, fibre| {
        ply_thickness::calculate(&PlyThicknessInput { areal_weight: weight, content, fibre_density: fibre, matrix_density: 1.30e-9 })
    };
    let resin = |value| PlyContent::ResinContent { value };
    for (weight, content, fibre, t, phi, rho) in [
        (134.0, 0.35, 1.79e-9, 0.130363, 0.574244, 1.581380e-9),
        (134.0, 0.35, 1.77e-9, 0.131209, 0.576989, 1.571185e-9),
    ] {
        let r = ply(weight, resin(content), fibre).unwrap();
        near(r.thickness, t, 1e-6);
        near(r.phi, phi, 1e-6);
        near(r.density, rho, 1e-15);
        assert_eq!(r.notes, [DetailNote::NoVoids]);
        for back in [PlyContent::Phi { value: r.phi }, PlyContent::Thickness { value: r.thickness }] {
            let back = ply(weight, back, fibre).unwrap();
            near(back.resin_content, content, 1e-12);
            near(back.thickness, r.thickness, 1e-12);
        }
    }
    near(ply(193.0, resin(0.37), 1.77e-9).unwrap().thickness, 0.1962, 5e-5);
    assert!(ply(134.0, PlyContent::Phi { value: 0.9068 }, 1.79e-9).unwrap().notes.contains(&DetailNote::HighFibreVolume { limit: 0.75 }));
    assert!(matches!(ply(134.0, PlyContent::Phi { value: 0.907 }, 1.79e-9), Err(DetailError::FibreVolume { .. })));
    // Thinner than the fibres alone.
    assert!(matches!(ply(134.0, PlyContent::Thickness { value: 0.05 }, 1.79e-9), Err(DetailError::FibreVolume { .. })));
    for value in [0.0, 1.0, f64::NAN] {
        assert_eq!(ply(134.0, resin(value), 1.79e-9), Err(DetailError::Value { field: "resin_content".into() }));
    }
    assert!(ply(134.0, resin(0.35), 0.0).is_err());
}
