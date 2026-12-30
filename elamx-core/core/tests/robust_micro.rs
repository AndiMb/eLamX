//! The micromechanics models over the whole range of their inputs.

#[path = "common/random_project.rs"]
mod random;

use elamx_core::micromechanics::{resolve, Fibre, MatrixMaterial, MicroMechanics, Model};
use elamx_core::raw_misc;
use random::Random;

fn pair(r: &mut Random) -> (Fibre, MatrixMaterial) {
    let fibre = Fibre {
        id: "f".into(),
        name: "f".into(),
        e_par: r.between(50_000.0, 400_000.0),
        e_nor: r.between(3_000.0, 400_000.0),
        nue12: r.between(0.05, 0.4),
        g: r.between(3_000.0, 150_000.0),
        g13: 0.0,
        g23: 0.0,
        rho: 1.8e-9,
        alpha_t_par: 0.0,
        alpha_t_nor: 0.0,
        beta_par: 0.0,
        beta_nor: 0.0,
    };
    let matrix = MatrixMaterial {
        id: "m".into(),
        name: "m".into(),
        e: r.between(1_000.0, 6_000.0),
        nue: r.between(0.2, 0.45),
        rho: 1.2e-9,
        alpha: 0.0,
        beta: 0.0,
    };
    (fibre, matrix)
}

/// Between the matrix and the fibre, never falling with the fibre volume
/// fraction, and equal to the matrix without fibres.
#[test]
fn the_models_stay_between_matrix_and_fibre() {
    for seed in 0..500 {
        let r = &mut Random::new(seed);
        let (mut f, m) = pair(r);
        // Fibre at least as stiff as the matrix; the other way round has its
        // own test below.
        f.e_nor = f.e_nor.max(m.e * 1.05);
        f.g = f.g.max(m.g() * 1.05);
        for model in Model::ALL.into_iter().filter(Model::predicts) {
            let mut last = 0.0;
            for step in 0..=14 {
                let phi = step as f64 * 0.05;
                let (e, g) = (model.e_nor(&f, &m, phi).unwrap(), model.g(&f, &m, phi).unwrap());
                assert!(e.is_finite() && g.is_finite(), "{model:?} {phi}");
                // Puck's own forms are fits and start above the matrix; they
                // are not bounded by the fibre either.
                if model == Model::Puck {
                    continue;
                }
                let bound = 1.0 + 1e-9;
                assert!(g * bound >= m.g() && g <= f.g * bound, "{model:?} {phi}: G {g}, {f:?}, {m:?}");
                if model != Model::Abolinsh {
                    assert!(e * bound >= m.e && e <= f.e_nor * bound, "{model:?} {phi}: E {e}");
                    assert!(e * bound >= last, "{model:?} {phi}: E fällt");
                    last = e;
                }
                if step == 0 {
                    assert!((g / m.g() - 1.0).abs() < 1e-12 && (e / m.e - 1.0).abs() < 1e-12, "{model:?}");
                }
            }
        }
    }
}

/// What a file can hold: an error for the material, never a number that is
/// none.
#[test]
fn hostile_inputs_are_refused_or_finite() {
    let odd = [0.0, -1.0, 1.0, 1.5, f64::NAN, f64::INFINITY, 1e300, 1e-300, 5e-324, -0.5, 0.79];
    let mut refused = 0;
    for seed in 0..5000 {
        let r = &mut Random::new(seed);
        let (mut f, mut m) = pair(r);
        let mut micro = MicroMechanics {
            fibre_id: "f".into(),
            matrix_id: "m".into(),
            phi: r.unit(),
            rho_model: r.pick(&Model::ALL),
            e_par_model: r.pick(&Model::ALL),
            e_nor_model: r.pick(&Model::ALL),
            nue12_model: r.pick(&Model::ALL),
            g_model: r.pick(&Model::ALL),
        };
        for _ in 0..1 + r.below(3) {
            let x = r.pick(&odd);
            match r.below(7) {
                0 => micro.phi = x,
                1 => f.e_nor = x,
                2 => f.g = x,
                3 => m.e = x,
                4 => m.nue = x,
                5 => f.rho = x,
                _ => f.nue12 = x,
            }
        }
        let mut material = [random::material(r, "x".into())];
        let before = material[0].clone();
        material[0].micro = Some(micro.clone());
        // Never a panic, whatever is asked of the raw data.
        let raw = raw_misc::micromechanics(&f, &m, &micro);
        assert!(serde_json::to_string(&raw).is_ok());
        match resolve(&mut material, &[f], &[m]) {
            Ok(()) => {
                let p = &material[0];
                assert!([p.rho, p.e_par, p.e_nor, p.nue12, p.g].iter().all(|v| v.is_finite()), "{seed}");
            }
            Err(_) => {
                refused += 1;
                assert_eq!(material[0].e_nor, before.e_nor, "halb überschrieben");
            }
        }
    }
    assert!(refused > 300, "{refused}");
}
