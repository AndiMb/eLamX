//! Times the ways to the critical load: cargo run --release --example critical
use elamx_core::clt::CltLaminate;
use elamx_core::model::{Laminate, Layer, Material};
use elamx_core::plate::*;
use std::time::Instant;

fn median<T>(mut run: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..200)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(run());
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[100]
}

fn main() {
    let mut laminate = Laminate::new("l", "l");
    laminate.symmetric = true;
    for angle in [45.0, -45.0, 0.0, 90.0, 0.0, 45.0, -45.0, 90.0] {
        laminate.layers.push(Layer::new("p", "", "m", angle, 0.125));
    }
    let material = Material::new("m", "", 141000.0, 9340.0, 0.35, 4500.0, 1.7e-9);
    let laminate = CltLaminate::new(&laminate, &[("m".to_string(), material)].into()).unwrap();
    println!("median ms            full  factor+shape  withstands  problem");
    for (ansatz, terms) in [(Ansatz::Beam, 6), (Ansatz::Beam, 10), (Ansatz::Legendre, 12), (Ansatz::Legendre, 20)] {
        let input = BucklingInput { n_x: -100.0, n_y: -20.0, n_xy: 30.0, m: terms, n: terms, ansatz, ..Default::default() };
        let problem = BucklingProblem::new(&input).unwrap();
        let factor = problem.critical_factor(&laminate).unwrap().unwrap();
        println!(
            "{:10} {terms:2}x{terms:<2} {:8.3} {:8.3} {:8.3} {:8.3}",
            format!("{ansatz:?}"),
            median(|| calculate_buckling(&laminate, &input).unwrap()),
            median(|| problem.critical_mode(&laminate).unwrap()),
            median(|| problem.withstands(&laminate, 0.9 * factor).unwrap()),
            median(|| BucklingProblem::new(&input).unwrap()),
        );
    }
}
