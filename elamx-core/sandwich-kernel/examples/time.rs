//! How long the kernel takes: `cargo run --release --example time`.

use elamx_sandwich_kernel::{element::Mat6, solve, Edge, Input, Material, Ply, Pressure};
use std::time::Instant;

fn iso(e: f64) -> Mat6 {
    let g = e / 2.6;
    Material { e: [e; 3], nu: [0.3; 3], g: [g; 3] }.stiffness().expect("possible")
}

fn main() {
    let lines = |l: f64, n: usize| (0..=n).map(|i| l * i as f64 / n as f64).collect();
    let layer = |t: f64, e: f64| vec![Ply { t, c: iso(e), prestress: [0.0; 3] }];
    for (nx, ny, nz) in [(12, 8, 2), (24, 16, 4), (40, 24, 4), (40, 40, 4)] {
        for modes in [0, 5] {
            let mut layers = vec![layer(1.0, 70000.0)];
            layers.extend((0..nz).map(|_| layer(20.0 / f64::from(nz), 70.0)));
            layers.push(layer(1.0, 70000.0));
            let input = Input {
                x: lines(500.0, nx),
                y: lines(300.0, ny),
                layers,
                edges: [Edge::Simple; 4],
                pressures: vec![Pressure { top: true, x: [-1e9, 1e9], y: [-1e9, 1e9], value: 0.01 }],
                membrane: [-1.0, 0.0, 0.0],
                modes,
                strip: false,
            };
            let time = Instant::now();
            let out = solve(input, &mut |_, _| true).expect("solvable");
            println!(
                "{nx} x {ny} x {nz}, {modes} modes: {:.0} ms, {} unknowns, factor {} MB, residual {:.0e}, first factor {:?}",
                time.elapsed().as_secs_f64() * 1e3,
                out.unknowns,
                out.factor_size * 8 / 1_000_000,
                out.residual,
                out.eigenvalues.first()
            );
        }
    }
}
