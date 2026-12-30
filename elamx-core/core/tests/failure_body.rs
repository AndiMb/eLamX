//! The failure bodies as they are drawn: the edges between the surfaces have to
//! lie in the mesh. As in eLamX's `FailureBodyMeshTest`.

#[path = "common/random.rs"]
mod random;

use elamx_core::failure::*;
use elamx_core::model::{Material, StressStrainState};
use random::Random;
use std::collections::HashMap;

/// The criteria whose bodies have edges in the mesh.
const CRITERIA: [&str; 19] = [
    MAX_STRESS_ID,
    ANSYS_HASHIN_ID,
    CHRISTENSEN_ID,
    EDGE_ID,
    FMC_ID,
    HASHIN_ID,
    MAYES_ID,
    PUCK_ID,
    ROTEM_ID,
    SUN_ID,
    TSAI_HILL_ID,
    ABAQUS_AZZI_TSAI_HILL_ID,
    MAX_STRAIN_ID,
    AUTODESK_HASHIN_ID,
    LS_DYNA_CHANG_CHANG_ID,
    LS_DYNA_TSAI_WU_ID,
    LS_DYNA_DAIMLER_CAMANHO_ID,
    LS_DYNA_DAIMLER_PINHO_ID,
    ZTL_ID,
];

fn cfrp() -> Material {
    let mut m = Material::new("m", "CFRP", 141_000.0, 9_340.0, 0.35, 4_500.0, 0.0);
    (m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) = (2080.0, 1250.0, 60.0, 140.0, 110.0);
    m.additional_values = default_additional_values();
    m
}

fn body(id: &str, material: &Material, quality: f64) -> Result<FailureBody, CriterionError> {
    failure_body(default_criterion_registry()[id].as_ref(), material, quality)
}

/// The faces, without those a patch has where it runs out in a point.
fn faces(body: &FailureBody) -> Vec<[[f64; 3]; 4]> {
    let mut faces = Vec::new();
    for patch in &body.patches {
        for rows in patch.windows(2) {
            for j in 0..rows[0].len() - 1 {
                let face = [rows[0][j], rows[0][j + 1], rows[1][j + 1], rows[1][j]].map(|p| p.expect("a closed body"));
                let (d, e) = (minus(face[2], face[0]), minus(face[3], face[1]));
                if norm(cross(d, e)) > 1.0e-9 * norm(d) * norm(e) {
                    faces.push(face);
                }
            }
        }
    }
    faces
}

/// 1/RF; without fibre stress the value on the given side of 0.
fn exposure(criterion: &dyn Criterion, m: &Material, stress: [f64; 3], side: f64) -> f64 {
    let mut s = stress;
    if s[0].abs() < 1.0e-6 * m.r_par_ten {
        s[0] = side * 1.0e-6 * m.r_par_ten;
    }
    let strain = [s[0] / m.e_par - m.nue12 * s[1] / m.e_par, s[1] / m.e_nor - m.nue12 * s[0] / m.e_par, s[2] / m.g];
    1.0 / criterion.reserve_factor(m, None, &StressStrainState { stress: s, strain }).unwrap().minimal_reserve_factor
}

fn check(id: &str, m: &Material, max_deviation: f64) {
    let registry = default_criterion_registry();
    let criterion = registry[id].as_ref();
    let faces = faces(&body(id, m, 1.0).unwrap());
    let mut size = [0.0_f64; 3];
    for point in faces.iter().flatten() {
        for k in 0..3 {
            size[k] = size[k].max(point[k].abs());
        }
    }
    let at = |what: &str, p: [f64; 3]| {
        format!("{id} {:?}: {what} {p:?}", [m.r_par_ten, m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear])
    };
    for face in &faces {
        for &point in face {
            let sides = [1.0, -1.0].map(|side| exposure(criterion, m, point, side));
            // On the step between tension and compression a point belongs to one of them.
            assert!(sides[0].min(sides[1]) < 1.0 + 1.0e-5 && sides[0].max(sides[1]) > 1.0 - 1.0e-5, "{} {sides:?}", at("point", point));
        }
        let middle = [0, 1, 2].map(|k| face.iter().map(|p| p[k]).sum::<f64>() / 4.0);
        if middle[0].abs() >= 1.0e-6 * size[0] {
            let deviation = 1.0 - exposure(criterion, m, middle, middle[0].signum());
            assert!(deviation.abs() < max_deviation, "{} is off by {deviation}", at("middle", middle));
        }
    }
    assert_closed(&at("open at", [0.0; 3]), &faces, size);
}

/// Every edge belongs to an even number of faces, otherwise there is a hole.
fn assert_closed(text: &str, faces: &[[[f64; 3]; 4]], size: [f64; 3]) {
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    for face in faces {
        let numbers = face.map(|p| {
            let p = [p[0] / size[0], p[1] / size[1], p[2] / size[2]];
            let known = points.iter().position(|q| (0..3).all(|k| (p[k] - q[k]).abs() < 1.0e-5));
            known.unwrap_or_else(|| {
                points.push(p);
                points.len() - 1
            })
        });
        for k in 0..4 {
            let (a, b) = (numbers[k], numbers[(k + 1) % 4]);
            if a != b {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
    }
    for ((a, b), count) in edges {
        assert!(count % 2 == 0, "{text}: the edge {:?} {:?} has {count} faces", points[a], points[b]);
    }
}

/// A grid whose lines miss the body's edges cuts them off: in the middle of
/// such a face the reserve factor is far from 1.
#[test]
fn the_edges_of_a_body_lie_in_its_mesh() {
    for id in CRITERIA {
        check(id, &cfrp(), if [LS_DYNA_DAIMLER_PINHO_ID, PUCK_ID].contains(&id) { 0.03 } else { 0.007 });
    }
}

#[test]
fn any_material_gives_a_closed_body() {
    let mut random = Random::new(7);
    for id in CRITERIA {
        let mut checked = 0;
        for i in 0..40 {
            let mut m = cfrp();
            m.e_nor = m.e_par * random.within(0.03, 1.0);
            m.g = m.e_par * random.within(0.02, 0.42);
            m.r_par_ten = random.within(100.0, 2100.0);
            m.r_par_com = random.within(400.0, 1600.0);
            m.r_nor_ten = random.within(20.0, 120.0);
            m.r_nor_com = random.within(40.0, 300.0);
            m.r_shear = random.within(20.0, 150.0);
            let mut keys: Vec<_> = m.additional_values.keys().cloned().collect();
            keys.sort();
            for key in keys {
                let value = m.additional_values.get_mut(&key).unwrap();
                *value = if *value == 0.0 { random.within(0.0, 2.0) } else { *value * random.within(0.7, 1.3) };
            }
            let usual = i % 2 == 0;
            if usual {
                m.r_par_ten = random.within(600.0, 2100.0);
                m.r_par_com = m.r_nor_com * random.within(3.0, 8.0);
                m.r_shear = m.r_nor_com * random.within(0.35, 0.85);
            }
            if body(id, &m, 1.0).is_ok() {
                // With unusual ratios only that the mesh is closed and on the surface counts.
                check(id, &m, if !usual { 0.3 } else if id == LS_DYNA_DAIMLER_PINHO_ID { 0.2 } else { 0.08 });
                checked += 1;
            }
        }
        assert!(checked > 15, "{id}: {checked}");
    }
}

/// With shear in fibre tension the reserve factor jumps where the fibre stress is 0.
#[test]
fn a_step_at_zero_fibre_stress_is_closed() {
    for id in CRITERIA {
        for value in [0.0, 0.5, 1.0, 1.5, 4.0] {
            let mut m = cfrp();
            for (key, v) in &mut m.additional_values {
                if key.ends_with(".beta") || key.ends_with(".alpha") {
                    *v = value;
                }
            }
            check(id, &m, 0.03);
        }
    }
}

#[test]
fn the_quality_refines_the_mesh() {
    for id in CRITERIA {
        let mut last = 0;
        for quality in [0.01, 0.5, 1.0, 2.0] {
            let count = faces(&body(id, &cfrp(), quality).unwrap()).len();
            assert!(if [MAX_STRAIN_ID, MAX_STRESS_ID].contains(&id) { count == 6 } else { count > last }, "{id} {quality}: {count}");
            last = count;
        }
    }
}

#[test]
fn there_is_no_body_without_strengths() {
    for id in CRITERIA {
        let mut m = cfrp();
        m.r_shear = 0.0;
        assert_eq!(body(id, &m, 1.0).is_ok(), id == MAX_STRAIN_ID, "{id}");
    }
}

#[test]
fn an_open_body_stays_a_grid() {
    let registry = default_criterion_registry();
    let grid = failure_envelope(registry[FIBRE_FAILURE_ID].as_ref(), &cfrp(), 1.0).unwrap();
    assert_eq!(body(FIBRE_FAILURE_ID, &cfrp(), 1.0).unwrap().patches, vec![grid.points]);
}

/// The largest deviation in the middle of a face.
fn deviation(criterion: &dyn Criterion, m: &Material, body: &FailureBody) -> f64 {
    let middles = faces(body).into_iter().map(|face| [0, 1, 2].map(|k| face.iter().map(|p| p[k]).sum::<f64>() / 4.0));
    middles.filter(|p| p[0].abs() > 1.0e-3).map(|p| (1.0 - exposure(criterion, m, p, p[0].signum())).abs()).fold(0.0, f64::max)
}

/// Whatever the material, no criterion is drawn worse than by the grid of
/// directions. The yield criteria of metals are also asked about a ply.
#[test]
fn no_body_is_worse_than_the_grid() {
    let mut random = Random::new(3);
    for (id, criterion) in default_criterion_registry() {
        for i in 0..20 {
            let mut m = random.material("m");
            if i % 2 == 0 && [VON_MISES_ID, TRESCA_ID].contains(&id.as_str()) {
                m.e_nor = m.e_par;
                m.g = m.e_par / 2.0 / (1.0 + m.nue12);
                (m.r_par_com, m.r_nor_ten, m.r_nor_com, m.r_shear) = (m.r_par_ten, m.r_par_ten, m.r_par_ten, m.r_par_ten / 3f64.sqrt());
            }
            let grid = FailureBody { patches: vec![failure_envelope(criterion.as_ref(), &m, 1.0).unwrap().points] };
            let (new, old) = [body(&id, &m, 1.0).unwrap(), grid].map(|b| deviation(criterion.as_ref(), &m, &b)).into();
            assert!(new <= old * (1.0 + 1.0e-9), "{id} {i}: {new} instead of {old}");
        }
    }
}

/// The body of ZTL is an ellipsoid between two planes, and the axis of the fibre
/// stress meets each plane on the rim of the cut.
#[test]
fn the_cut_ellipsoid_is_closer_than_the_grid_for_any_material() {
    let criterion = &default_criterion_registry()[ZTL_ID];
    let mut random = Random::new(3);
    for i in 0..300 {
        let mut m = random.material("m");
        if i % 2 == 0 {
            m.additional_values.insert("ztl.f12_star".into(), random.within(-0.95, 0.95));
        }
        let grid = FailureBody { patches: vec![failure_envelope(criterion.as_ref(), &m, 1.0).unwrap().points] };
        let (new, old) = [body(ZTL_ID, &m, 1.0).unwrap(), grid].map(|b| deviation(criterion.as_ref(), &m, &b)).into();
        assert!(new < old, "{i}: {new} instead of {old}");
        check(ZTL_ID, &m, old);
    }
}

#[test]
fn a_grid_has_no_hole_at_its_tip() {
    let grid = failure_envelope(default_criterion_registry()[MAX_STRESS_ID].as_ref(), &cfrp(), 1.0).unwrap();
    assert_eq!(grid.points.iter().flatten().filter(|p| p.is_none()).count(), 0);
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: [f64; 3]) -> f64 {
    a.iter().map(|v| v * v).sum::<f64>().sqrt()
}
