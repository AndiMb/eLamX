//! What the batch mode does not print, compared with a dump of eLamX's own
//! classes: the hole's edge, spring-in, the micromechanics models and the
//! solver decks. The dump program and how to run it are in
//! `golden/java/DumpExtras.java` and `golden/README.md`.

use elamx_core::clt::CltLaminate;
use elamx_core::cutout::{self, CutoutGeometry, CutoutInput};
use elamx_core::export::{export, AnsysLayout, ExportOptions, ExportTarget, LsDynaCard, NastranFormat};
use elamx_core::micromechanics::{Fibre, MatrixMaterial, Model};
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::spring_in::{self, SpringInInput, SpringInModel};
use std::collections::HashMap;

fn golden(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/golden/java/{name}", env!("CARGO_MANIFEST_DIR")))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The three materials of `DumpExtras.material`.
fn materials() -> HashMap<String, Material> {
    let table = [
        [141_000.0, 9_340.0, 0.35, 4_500.0, 1.7e-9],
        [54_000.0, 53_000.0, 0.045, 3_500.0, 1.5e-9],
        [70_000.0, 70_000.0, 0.3, 70_000.0 / 2.6, 2.7e-9],
    ];
    table
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut m = Material::new(i.to_string(), format!("Mat{i}"), p[0], p[1], p[2], p[3], p[4]);
            let metal = i == 2;
            m.alpha_t_par = if metal { 2.3e-5 } else { 1.2e-7 };
            m.alpha_t_nor = if metal { 2.3e-5 } else { 3.1e-5 };
            m.beta_nor = if metal { 0.0 } else { 0.3 };
            m.r_par_ten = 1500.5;
            m.r_par_com = 900.25;
            m.r_nor_ten = 41.5;
            m.r_nor_com = 186.0;
            m.r_shear = 83.0;
            if i == 0 {
                m.g13 = 4400.0;
                m.g23 = 3100.0;
            }
            (i.to_string(), m)
        })
        .collect()
}

/// `symmetric middle invert offset material:angle:thickness …`
fn laminate(text: &str) -> Laminate {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut l = Laminate::new("l", "Lam");
    l.symmetric = words[0] == "true";
    l.with_middle_layer = words[1] == "true";
    l.invert_z = words[2] == "true";
    l.offset = words[3].parse().unwrap();
    for (i, ply) in words[4..].iter().enumerate() {
        let p: Vec<&str> = ply.split(':').collect();
        l.layers.push(Layer::new(format!("{i}"), "L", p[0], p[1].parse().unwrap(), p[2].parse().unwrap()));
    }
    l
}

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace().map(|w| w.parse().unwrap()).collect()
}

fn clt(text: &str) -> CltLaminate {
    CltLaminate::new(&laminate(text), &materials()).unwrap()
}

#[test]
fn the_edge_of_the_hole_matches_elamx() {
    let text = golden("cutout_java.txt");
    let mut lines = text.lines().peekable();
    let (mut cases, mut worst) = (0, 0.0_f64);
    while let Some(head) = lines.next() {
        let head: Vec<&str> = head.split_whitespace().collect();
        let (a, b): (f64, f64) = (head[2].parse().unwrap(), head[3].parse().unwrap());
        let terms = head[4].parse().unwrap();
        let stack = lines.next().unwrap().strip_prefix("laminate ").unwrap();
        let f = numbers(lines.next().unwrap().strip_prefix("loads ").unwrap());
        let plate = clt(stack);
        assert_eq!(plate.is_symmetric().to_string(), head[5], "{stack}");
        let input = CutoutInput {
            geometry: match head[1] {
                "0" => CutoutGeometry::Circular { a },
                "1" => CutoutGeometry::Elliptical { a, b },
                "2" => CutoutGeometry::Square { a, terms },
                _ => CutoutGeometry::Rectangular { a, b, terms },
            },
            n_x: f[0],
            n_y: f[1],
            n_xy: f[2],
            m_x: f[3],
            m_y: f[4],
            m_xy: f[5],
            values: 25,
            ..Default::default()
        };
        let result = cutout::calculate(&plate, &input).unwrap_or_else(|e| panic!("{head:?} {stack}: {e}"));
        let expected: Vec<Vec<f64>> = std::iter::from_fn(|| {
            lines.next_if(|l| !l.starts_with("case")).map(numbers)
        })
        .collect();
        assert_eq!(expected.len(), result.points.len());
        // Forces and moments have their own size each.
        let size = |r: std::ops::Range<usize>| {
            expected.iter().flat_map(|e| e[r.clone()].to_vec()).fold(1.0_f64, |m, v| m.max(v.abs()))
        };
        let (force, moment) = (size(1..4), size(4..7));
        for (e, p) in expected.iter().zip(&result.points) {
            let turn = (e[0] - p.alpha).rem_euclid(180.0);
            assert!(turn.min(180.0 - turn) < 1e-7, "{head:?}: Winkel {} statt {}", p.alpha, e[0]);
            for (value, reference, scale) in [
                (p.n_x, e[1], force),
                (p.n_y, e[2], force),
                (p.n_xy, e[3], force),
                (p.m_x, e[4], moment),
                (p.m_y, e[5], moment),
                (p.m_xy, e[6], moment),
                (p.n_theta, e[7], force),
                (p.m_theta, e[8], moment),
            ] {
                let off = (value - reference).abs() / scale;
                worst = worst.max(off);
                assert!(off < 1e-6, "{head:?} {stack} bei {}: {value} statt {reference}", e[0]);
            }
        }
        cases += 1;
    }
    println!("{cases} Fälle, größte Abweichung {worst:e}");
    assert_eq!(cases, 80);
}

#[test]
fn spring_in_matches_elamx() {
    let text = golden("micro_springin_java.txt");
    for line in text.lines() {
        let (values, stack) = line.split_once(" | ").unwrap();
        let v: Vec<&str> = values.split_whitespace().collect();
        let n = |i: usize| v[i].parse::<f64>().unwrap();
        let input = SpringInInput {
            model: if v[0] == "true" {
                SpringInModel::EnhancedRadford { eps_thickness: n(1), eps_circumferential: n(2) }
            } else {
                SpringInModel::SimpleRadford
            },
            angle: n(3),
            alphat_thick: n(4),
            base_temp: n(5),
            hardening_temp: n(6),
            zero_deg_as_circum_dir: v[7] == "true",
            ..Default::default()
        };
        let got = spring_in::calculate(&clt(stack), &input).unwrap().delta_angle;
        assert!((got - n(8)).abs() <= 1e-12 * n(8).abs().max(1.0), "{line}: {got}");
    }
    assert_eq!(text.lines().count(), 40);
}

#[test]
fn the_micromechanics_models_match_elamx() {
    let text = golden("micro_java.txt");
    for line in text.lines() {
        let (code, rest) = line.split_once(' ').unwrap();
        let v = numbers(rest);
        let model = *Model::ALL.iter().find(|m| m.code() == code).unwrap();
        let fibre = Fibre {
            id: "f".into(),
            name: "f".into(),
            e_par: v[0],
            e_nor: v[1],
            nue12: v[2],
            g: v[3],
            g13: 0.0,
            g23: 0.0,
            rho: v[4],
            alpha_t_par: 0.0,
            alpha_t_nor: 0.0,
            beta_par: 0.0,
            beta_nor: 0.0,
        };
        let matrix = MatrixMaterial {
            id: "m".into(),
            name: "m".into(),
            e: v[5],
            nue: v[6],
            rho: v[7],
            alpha: 0.0,
            beta: 0.0,
        };
        let phi = v[8];
        for (name, got, expected) in [
            ("E11", model.e_par(&fibre, &matrix, phi), v[9]),
            ("E22", model.e_nor(&fibre, &matrix, phi), v[10]),
            ("nue12", model.nue12(&fibre, &matrix, phi), v[11]),
            ("G12", model.g(&fibre, &matrix, phi), v[12]),
        ] {
            let got = got.unwrap();
            assert!(
                (got - expected).abs() <= 1e-12 * expected.abs() || (got.is_nan() && expected.is_nan()),
                "{line}\n{name}: {got} statt {expected}"
            );
        }
    }
    assert_eq!(text.lines().count(), 140);
}

/// Character by character: a solver reads the deck by its columns.
#[test]
fn the_decks_match_elamx() {
    let text = golden("export_java.txt");
    let mut decks = 0;
    let mut wrong = Vec::new();
    for deck in text.split("=== ").skip(1) {
        let (head, body) = deck.split_once('\n').unwrap();
        let (kind, stack) = head.split_once(" | ").unwrap();
        let (solver, all) = kind.split_once(' ').unwrap();
        let dyna = |card, mass, length| ExportTarget::LsDyna { card, mass, length, time: 1.0 };
        let target = match solver {
            "abaqus" => ExportTarget::Abaqus,
            "ansys_section" => ExportTarget::Ansys { layout: AnsysLayout::Section },
            "ansys_real" => ExportTarget::Ansys { layout: AnsysLayout::Real },
            "nastran_small" => ExportTarget::Nastran { format: NastranFormat::Small },
            "nastran_large" => ExportTarget::Nastran { format: NastranFormat::Large },
            "nastran_free" => ExportTarget::Nastran { format: NastranFormat::Free },
            "lsdyna_22" => dyna(LsDynaCard::Mat22, 1.0, 1.0),
            "lsdyna_54" => dyna(LsDynaCard::Mat54, 1000.0, 0.001),
            "lsdyna_55" => dyna(LsDynaCard::Mat55, 1.0, 1.0),
            "lsdyna_58" => dyna(LsDynaCard::Mat58, 1000.0, 0.001),
            other => panic!("{other}"),
        };
        let all = all == "true";
        let got = export(&laminate(stack), &materials(), target, ExportOptions { hygrothermal: all, strength: all })
            .unwrap();
        decks += 1;
        for (n, (a, b)) in got.trim_end().lines().zip(body.trim_end().lines()).enumerate() {
            if a != b {
                wrong.push(format!("{head}, Zeile {n}\n  Rust {a:?}\n  Java {b:?}"));
                break;
            }
        }
        if got.trim_end().lines().count() != body.trim_end().lines().count() {
            wrong.push(format!("{head}: andere Zeilenzahl"));
        }
    }
    assert!(wrong.is_empty(), "{} von {decks}:\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(decks, 60);
}
