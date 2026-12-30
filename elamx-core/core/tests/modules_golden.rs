//! Draping and sandwich against eLamX (Java): random inputs, calculated there by
//! golden/modules/ModulesGolden.java.

use elamx_core::draping::{drape, DrapingInput};
use elamx_core::failure::default_additional_values;
use elamx_core::sandwich::{calculate, SandwichCheck, SandwichRequest, SandwichStructure};
use serde_json::Value;

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn close(message: &str, expected: f64, found: f64, tolerance: f64) {
    let same = (expected.is_nan() && !found.is_finite()) || (expected - found).abs() <= tolerance;
    assert!(same, "{message}: eLamX {expected}, here {found}");
}

#[test]
fn drapings_match() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("golden/modules/draping.json")).unwrap();
    assert!(cases.len() >= 200);
    for case in cases {
        let input: DrapingInput = serde_json::from_value(case["input"].clone()).unwrap();
        let name = case["input"].to_string();
        let net = drape(&input, &input.body.surface(&input.dimensions).unwrap()).unwrap();
        assert_eq!(case["cells"].as_u64().unwrap() as usize, net.len(), "{name}");
        let f = net.figures();
        for (key, found, tolerance) in [
            ("maximum_shear", f.maximum_shear, 1e-4),
            ("mean_shear", f.mean_shear, 1e-5),
            ("maximum_deviation", f.maximum_deviation, 1e-4),
            ("mean_deviation", f.mean_deviation, 1e-5),
            ("maximum_thickness_factor", f.maximum_thickness_factor, 1e-5),
            ("coverage", f.coverage, 1e-9),
            ("covered_area", f.covered_area, 1e-9 * f.body_area),
            ("pattern_area", f.pattern_area, 1e-7 * f.body_area),
            ("body_area", f.body_area, 1e-9 * f.body_area),
            ("share_above_10", f.shares_above[10], 1e-9),
            ("share_above_45", f.shares_above[45], 1e-9),
        ] {
            close(&format!("{key} of {name}"), number(&case[key]), found, tolerance);
        }
        for sample in case["samples"].as_array().unwrap() {
            let v: Vec<f64> = sample.as_array().unwrap().iter().map(number).collect();
            let c = net.cell([v[0] as i32, v[1] as i32]).unwrap_or_else(|| panic!("no cell {} {} in {name}", v[0], v[1]));
            let (p, q) = (net.point(c, [0.5; 2]), net.pattern_point(c, [0.5; 2]));
            let angles = [net.shear()[c], net.warp_deviation()[c], net.weft_deviation()[c]].map(f64::from);
            let found = [angles[0], angles[1], angles[2], net.area()[c], net.thickness_factor(c), p[0], p[1], p[2], q[0], q[1]];
            for (k, (expected, found)) in v[2..].iter().zip(found).enumerate() {
                close(&format!("{k} of cell {} {} in {name}", v[0], v[1]), *expected, found, 1e-4);
            }
        }
    }
}

#[test]
fn sandwiches_match() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("golden/modules/sandwich.json")).unwrap();
    assert!(cases.len() >= 60);
    let threads: Vec<_> = (0..4)
        .map(|t| {
            let cases: Vec<Value> = cases.iter().skip(t).step_by(4).cloned().collect();
            std::thread::spawn(move || cases.iter().for_each(sandwich_matches))
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

/// eLamX counts the displacements of a specimen from three of its corners, here
/// they count from the supports. Back to the corners.
fn from_corners(u: &mut [f64], x: &[f64], y: &[f64], thickness: [f64; 3]) {
    let (nx, ny) = (x.len(), y.len());
    let w = |i: usize, j: usize| u[((nx + i) * ny + j) * 3 + 2];
    let b = (w(nx - 1, 0) - w(0, 0)) / (x[nx - 1] - x[0]);
    let c = (w(0, ny - 1) - w(0, 0)) / (y[ny - 1] - y[0]);
    let a = w(0, 0) - b * x[0] - c * y[0];
    let z = [-thickness[1] / 2.0 - thickness[0], 0.0, thickness[1] / 2.0 + thickness[2]];
    for (n, u) in u.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (surface, i, j) = (n / ny / nx, n / ny % nx, n % ny);
        u[0] += b * z[surface];
        u[1] += c * z[surface];
        u[2] -= a + b * x[i] + c * y[j];
    }
}

fn sandwich_matches(case: &Value) {
    let mut request: SandwichRequest = serde_json::from_value(case["request"].clone()).unwrap();
    // eLamX has its own names for these
    request.materials.values_mut().for_each(|m| m.additional_values = default_additional_values());
    let name = case["request"]["input"].to_string();
    let solution = calculate(&request, &mut |_| true).unwrap_or_else(|error| panic!("{error} {name}"));
    let s = &solution.summary;
    assert!(case["error"].is_null(), "eLamX: {} {name}", case["error"]);
    let reserves = case["reserves"].as_object().unwrap();
    assert_eq!(reserves.len(), s.reserves.len(), "{:?} {name}", s.warnings);
    for reserve in &s.reserves {
        let check = serde_json::to_value(reserve.check).unwrap();
        let expected = number(&reserves[check.as_str().unwrap()]);
        if reserve.check == SandwichCheck::Buckling && s.buckling_bound {
            // Both on the safe side; here after fewer steps
            let found = reserve.value.unwrap();
            assert!(found > 0.01 * expected && found <= expected * (1.0 + 1e-5), "{found} {expected} {name}");
            continue;
        }
        // The stress through the core is the small difference of large strains
        let tolerance = if reserve.check == SandwichCheck::CoreNormal { 2e-4 } else { 1e-5 };
        close(&format!("{check} of {name}"), expected, reserve.value.unwrap_or(f64::INFINITY), tolerance * expected.abs());
    }
    assert_eq!(case["critical"], serde_json::to_value(s.critical).unwrap(), "{name}");
    assert_eq!(case["warnings"], s.warnings.len(), "{name}");
    assert_eq!(case["unknowns"], s.unknowns, "{name}");
    close(&format!("deflection of {name}"), number(&case["deflection"]), s.deflection, 1e-6 * s.deflection.abs());
    close(&format!("mass of {name}"), number(&case["area_weight"]), s.area_weight, 1e-12 * s.area_weight);
    let eigenvalues = case["eigenvalues"].as_array().unwrap();
    assert_eq!(eigenvalues.len(), s.eigenvalues.len(), "{name}");
    for (expected, found) in eigenvalues.iter().zip(&s.eigenvalues) {
        if !s.buckling_bound {
            close(&format!("buckling of {name}"), number(expected), *found, 1e-5 * found.abs());
        }
    }
    let (nx, ny) = (solution.x.len(), solution.y.len());
    assert_eq!([number(&case["grid"][0]), number(&case["grid"][1])], [nx as f64, ny as f64]);
    let mut u = solution.output.displacement.clone();
    if request.input.structure == SandwichStructure::Bending {
        from_corners(&mut u, &solution.x, &solution.y, s.thickness);
    }
    let largest = u.iter().fold(0f64, |m, v| m.max(v.abs()));
    for sample in case["samples"].as_array().unwrap() {
        let v: Vec<f64> = sample.as_array().unwrap().iter().map(number).collect();
        let (i, j) = (v[0] as usize, v[1] as usize);
        for surface in 0..3 {
            let found = u[((surface * nx + i) * ny + j) * 3 + surface];
            close(&format!("displacement {surface} at {i} {j} of {name}"), v[2 + surface], found, 1e-6 * largest);
            // Reserves of points with hardly any load are the quotient of rounding errors
            let (expected, found) = (v[5 + surface], solution.fields[surface][i * (ny - 1) + j]);
            if !(expected > 1e6) {
                close(&format!("reserve {surface} at {i} {j} of {name}"), expected, found, 1e-4 * expected.abs());
            }
        }
    }
}
