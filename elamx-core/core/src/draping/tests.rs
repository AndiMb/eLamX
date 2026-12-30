//! Checks against closed solutions and published results, and with extreme input.
//! Reference: eLamX2/Draping/test/unit/src/de/elamx/draping/
//! {DrapingCalculatorTest,SurfaceTest}.java

use super::surface::{minus, norm, Ellipsoid, Vec3};
use super::*;
use std::f64::consts::PI;

const SAMPLES: [f64; 7] = [-0.93, -0.51, -0.17, 0.0, 0.33, 0.71, 0.97];

fn surface(body: Body) -> Surface {
    body.surface(&body.initial_dimensions()).unwrap()
}

/// A sphere with R = 100 whose net goes on below the equator.
fn sphere() -> Surface {
    Surface::new(Box::new(Ellipsoid::new(100.0, 100.0, 100.0, -0.9)))
}

fn input(s: &Surface, start: [f64; 2], angle: f64, cells: f64, fabric: Fabric) -> DrapingInput {
    DrapingInput {
        body: Body::Plane, // Only a name, the surface counts
        dimensions: vec![],
        start_u: start[0],
        start_v: start[1],
        warp_angle: angle,
        weave_angle: 90.0,
        spacing: s.size() / cells,
        fabric,
        start_line: StartLine::Geodesic,
    }
}

fn net(s: &Surface, start: [f64; 2], angle: f64, cells: f64, fabric: Fabric) -> DrapedNet {
    drape(&input(s, start, angle, cells, fabric), s).unwrap()
}

fn close(message: &str, expected: f64, found: f64, tolerance: f64) {
    assert!((expected - found).abs() <= tolerance, "{message}: expected {expected}, found {found}");
}

/// Smooth, reproducible numbers in 0..1.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }
}

// ---- Surfaces -------------------------------------------------------------

#[test]
fn points_lie_on_the_surface_and_lead_back() {
    for body in BODIES {
        let s = surface(body);
        for (u, v) in SAMPLES.iter().flat_map(|u| SAMPLES.map(|v| (*u, v))) {
            let p = s.point(u, v);
            close(&format!("{body:?} {u} {v}"), 0.0, s.shape().value(&p).0, 1e-10 * s.size());
            assert!(s.shape().margin(&p) > 0.0 && s.shape().is_usable(&p, 0.5), "{body:?}");
            let c = s.coordinates(&p);
            close("u", u, c[0], 1e-7);
            close("v", v, c[1], 1e-7);
        }
    }
}

#[test]
fn derivatives_are_exact() {
    let e = 1e-4;
    for body in BODIES {
        let s = surface(body);
        for (u, v) in SAMPLES.iter().flat_map(|u| SAMPLES.map(|v| (*u, v))) {
            let p = s.point(u, v);
            let (_, g) = s.shape().value(&p);
            let h = s.shape().hessian(&p);
            let full = [[h[0], h[3], h[4]], [h[3], h[1], h[5]], [h[4], h[5], h[2]]];
            for k in 0..3 {
                let at = |d: f64| {
                    let mut x = p;
                    x[k] += d;
                    s.shape().value(&x)
                };
                let ((up, a), (down, b)) = (at(e), at(-e));
                close(&format!("{body:?} {u} {v}"), g[k], (up - down) / (2.0 * e), 1e-5);
                for m in 0..3 {
                    close(&format!("{body:?} {u} {v}"), full[k][m], (a[m] - b[m]) / (2.0 * e), 1e-5);
                }
            }
        }
    }
}

#[test]
fn curvature_matches_known_values() {
    let curvature = |body: Body, u: f64, v: f64| {
        let s = surface(body);
        s.gaussian_curvature(&s.point(u, v))
    };
    for (u, v) in SAMPLES.iter().flat_map(|u| SAMPLES.map(|v| (*u, v))) {
        for body in [Body::Plane, Body::Cylinder, Body::Cone] {
            close("developable", 0.0, curvature(body, u, v), 1e-15);
        }
        close("sphere", 1e-4, curvature(Body::Hemisphere, u, v), 1e-14);
        // Torus: cos θ / (r (R + r cos θ))
        let c = (PI / 2.0 * (1.0 - v)).cos();
        close("torus", c / (70.0 * (200.0 + 70.0 * c)), curvature(Body::PipeBend, u, v), 1e-14);
    }
    // At the top: product of the principal curvatures
    close("saddle", -1.0 / (250.0 * 250.0), curvature(Body::Saddle, 0.0, 0.0), 1e-14);
    close("paraboloid", (2.0 * 80.0 / (150.0 * 150.0f64)).powi(2), curvature(Body::Paraboloid, 0.0, 0.0), 1e-14);
    close("ellipsoid", 70.0 / (160.0 * 160.0) * 70.0 / (100.0 * 100.0), curvature(Body::Ellipsoid, 0.0, 0.0), 1e-14);
    close("dome", 1e-4, curvature(Body::Dome, 0.0, 0.0), 1e-14);
}

#[test]
fn area_matches_known_values() {
    close("plane", 90000.0, surface(Body::Plane).area(), 1e-6);
    close("cylinder", PI * 100.0 * 300.0, surface(Body::Cylinder).area(), 10.0);
    close("sphere", 2.0 * PI * 1e4, surface(Body::Hemisphere).area(), 20.0);
    close("torus", PI / 2.0 * 200.0 * PI * 70.0, surface(Body::PipeBend).area(), 20.0);
    close("cone", PI * (50.0 + 130.0) / 2.0 * 300f64.hypot(80.0), surface(Body::Cone).area(), 10.0);
}

/// The arcs of the meridian meet without a kink, the flange is flat.
#[test]
fn dome_is_smooth() {
    let s = surface(Body::Dome);
    let sin = 70f64.to_radians().sin();
    for r in [100.0 * sin, 125.0 * sin] {
        let ((a, ga), (b, gb)) = (s.shape().value(&[r - 1e-7, 0.0, 0.0]), s.shape().value(&[r + 1e-7, 0.0, 0.0]));
        close("height", a, b, 1e-6);
        ga.iter().zip(&gb).for_each(|(a, b)| close("slope", *a, *b, 1e-4));
    }
    close("top", 125.0 * (1.0 - 70f64.to_radians().cos()), s.point(0.0, 0.0)[2], 1e-9);
    assert_eq!(0.0, s.point(1.0, 1.0)[2]);
}

#[test]
fn limits_are_checked() {
    for body in BODIES {
        for k in 0..body.parameters().len() {
            for bad in [f64::NAN, f64::INFINITY, -1.0, 1e9] {
                let mut v = body.initial_dimensions();
                v[k] = bad;
                assert_eq!(body.surface(&v).err().unwrap().field, body.parameters()[k].name);
            }
        }
        assert!(body.surface(&[]).is_err());
        let range = SpacingRange::of(&surface(body));
        assert!(range.minimum <= range.initial && range.initial <= range.maximum, "{body:?} {range:?}");
    }
    let s = surface(Body::Plane);
    let good = input(&s, [0.0; 2], 0.0, 60.0, Fabric::Woven);
    type Change = fn(&mut DrapingInput);
    let changes: [(&str, Change); 6] = [
        ("spacing", |i| i.spacing = 0.01),
        ("spacing", |i| i.spacing = f64::NAN),
        ("start_u", |i| i.start_u = 1.1),
        ("start_v", |i| i.start_v = f64::NAN),
        ("weave_angle", |i| i.weave_angle = 10.0),
        ("warp_angle", |i| i.warp_angle = f64::INFINITY),
    ];
    for (field, change) in changes {
        let mut bad = good.clone();
        change(&mut bad);
        assert_eq!(drape(&bad, &s).err().unwrap().field, field);
    }
}

// ---- Developable surfaces -------------------------------------------------

#[test]
fn plane_stays_unsheared() {
    let plane = Body::Plane.surface(&[400.0, 250.0]).unwrap();
    for fabric in [Fabric::Woven, Fabric::Unidirectional] {
        for angle in [0.0, 27.0, 45.0, -80.0] {
            let f = net(&plane, [0.4, -0.7], angle, 47.0, fabric).figures();
            close("shear", 0.0, f.maximum_shear, 1e-5);
            close("deviation", 0.0, f.maximum_deviation, 1e-5);
            close("coverage", 1.0, f.coverage, 1e-3);
            close("pattern", 100000.0, f.pattern_area, 100.0);
            close("thickness", 1.0, f.maximum_thickness_factor, 1e-9);
        }
    }
}

/// Cylinder and cone can be unrolled: the shear angle vanishes with the square of
/// the mesh size.
#[test]
fn developable_surfaces_converge_to_zero_shear() {
    for body in [Body::Cylinder, Body::Cone] {
        let s = surface(body);
        for fabric in [Fabric::Woven, Fabric::Unidirectional] {
            let [coarse, fine] = [40.0, 80.0].map(|cells| net(&s, [0.0; 2], 30.0, cells, fabric).figures().maximum_shear);
            assert!(coarse < 0.6, "{body:?} {coarse}");
            // On the cylinder all cells are congruent, coarse ones do not shear either
            if coarse >= 1e-6 {
                close(&format!("{body:?} {fabric:?}"), 4.0, coarse / fine, 1.0);
            }
        }
    }
    let f = net(&surface(Body::Cylinder), [0.3, 0.2], 0.0, 50.0, Fabric::Woven).figures();
    close("shear", 0.0, f.maximum_shear, 1e-4);
    close("deviation", 0.0, f.maximum_deviation, 1e-4);
    close("coverage", 1.0, f.coverage, 2e-3);
}

// ---- Sphere ---------------------------------------------------------------

/// Angle between the yarns on the unit sphere when warp and weft start on great
/// circles at the pole: it depends on s = u v only and satisfies
/// s ω'' + ω' + sin ω = 0 with ω(0) = π/2 (P. D. Howell, H. Ockendon, J. R.
/// Ockendon: Draping woven sheets, ANZIAM J. 62 (2020) 355, eq. 49).
fn similarity_solution(step: f64, count: usize) -> Vec<f64> {
    // Series around s = 0, then Runge-Kutta
    let mut s = 1e-3;
    let mut w = PI / 2.0 - s + s * s * s / 18.0;
    let mut d = -1.0 + s * s / 6.0;
    let mut omega = vec![PI / 2.0];
    for k in 1..count {
        let h = (k as f64 * step - s) / 20.0;
        for _ in 0..20 {
            let slope = |w: f64, d: f64, s: f64| -(d + w.sin()) / s;
            let (k1, l1) = (d, slope(w, d, s));
            let (k2, l2) = (d + h / 2.0 * l1, slope(w + h / 2.0 * k1, d + h / 2.0 * l1, s + h / 2.0));
            let (k3, l3) = (d + h / 2.0 * l2, slope(w + h / 2.0 * k2, d + h / 2.0 * l2, s + h / 2.0));
            let (k4, l4) = (d + h * l3, slope(w + h * k3, d + h * l3, s + h));
            w += h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            d += h / 6.0 * (l1 + 2.0 * l2 + 2.0 * l3 + l4);
            s += h;
        }
        omega.push(w);
    }
    omega
}

#[test]
fn sphere_matches_the_sine_gordon_solution() {
    let step = 0.001;
    let exact = similarity_solution(step, 1500);
    // Largest error of the shear angle, up to 60° of shear
    let error = |cells: f64| {
        let net = net(&sphere(), [0.0; 2], 0.0, cells, Fabric::Woven);
        let h = net.input().spacing / 100.0;
        let mut error: f64 = 0.0;
        for c in 0..net.len() {
            let [i, j] = net.number(c).map(|n| f64::from(n) + 0.5);
            let s = (i * j).abs() * h * h / step;
            if s < 1400.0 {
                let k = s as usize;
                let w = exact[k] + (s - k as f64) * (exact[k + 1] - exact[k]);
                error = error.max((f64::from(net.shear()[c]) - (i * j).signum() * (90.0 - w.to_degrees())).abs());
            }
        }
        error
    };
    let [coarse, fine, finest] = [50.0, 100.0, 200.0].map(error);
    assert!(coarse < 0.5, "{coarse}");
    close("order", 4.0, coarse / fine, 0.7);
    close("order", 4.0, fine / finest, 0.7);
}

/// The same paper: ω becomes zero at u = v = 1.3644 at the height z = -0.6847. The
/// net ends at 10° already; its last cells are continued to zero.
#[test]
fn net_on_the_sphere_runs_to_the_published_cusp() {
    let net = net(&sphere(), [0.0; 2], 0.0, 200.0, Fabric::Woven);
    let h = net.input().spacing / 100.0;
    let count = (0..).take_while(|k| net.cell([*k, *k]).is_some()).count();
    let at = [0, 1, 2].map(|i| {
        let k = count - 1 - 2 * i;
        let c = net.cell([k as i32; 2]).unwrap();
        let z = (net.point(c, [0.5; 2])[2] - 90.0) / 100.0;
        (90.0 - f64::from(net.shear()[c]), ((k as f64 + 0.5) * h).powi(2), z)
    });
    // Parabola through three points at ω = 0
    let extrapolate = |y: [f64; 3]| {
        let x = at.map(|p| p.0);
        (0..3).map(|i| (i, (i + 1) % 3, (i + 2) % 3)).map(|(i, a, b)| y[i] * x[a] * x[b] / ((x[i] - x[a]) * (x[i] - x[b]))).sum::<f64>()
    };
    close("u", 1.3644, extrapolate(at.map(|p| p.1)).sqrt(), 0.005);
    close("z", -0.6847, extrapolate(at.map(|p| p.2)), 0.01);
}

/// Shear angle on the diagonal over the polar angle after K. Kim, T. Suzuki,
/// M. Takatera: Measurements and prediction of fabric surface fitting ability under
/// low tension (Shinshu University), appendix 1.
#[test]
fn sphere_matches_the_published_table() {
    let net = net(&surface(Body::Hemisphere), [0.0; 2], 0.0, 200.0, Fabric::Woven);
    for (angle, expected) in [(5.0, 24.3), (10.0, 34.8), (15.0, 43.2), (20.0, 50.7), (25.0, 57.5), (30.0, 63.9)] {
        let mut last = (0.0, 0.0);
        for k in 0.. {
            let c = net.cell([k, k]).unwrap();
            let p = net.point(c, [0.5; 2]);
            let here = (f64::from(net.shear()[c]), p[0].hypot(p[1]).atan2(p[2]).to_degrees());
            if here.0 >= angle {
                close("polar angle", expected, last.1 + (angle - last.0) / (here.0 - last.0) * (here.1 - last.1), 0.15);
                break;
            }
            last = here;
        }
    }
}

/// On the sphere the plane section through the normal is a great circle, on the
/// cylinder at an angle to the axis it is not.
#[test]
fn sections_are_geodesic_only_on_the_sphere() {
    for body in [Body::Hemisphere, Body::Cylinder] {
        let s = surface(body);
        let mut i = input(&s, [0.2, 0.3], 30.0, 60.0, Fabric::Woven);
        let geodesic = drape(&i, &s).unwrap().figures().maximum_shear;
        i.start_line = StartLine::Section;
        let section = drape(&i, &s).unwrap().figures().maximum_shear;
        if body == Body::Hemisphere {
            close("sphere", geodesic, section, 1e-4);
        } else {
            assert!(section > 5.0, "{section}");
        }
    }
}

// ---- All surfaces ---------------------------------------------------------

#[test]
fn edges_have_the_mesh_size() {
    for body in BODIES {
        let s = surface(body);
        let net = net(&s, [0.3, -0.2], 20.0, 50.0, Fabric::Woven);
        let h = net.input().spacing;
        assert!(net.len() > 100, "{body:?}");
        let distance = |a: Vec3, b: Vec3| norm(&minus(&a, &b));
        for c in 0..net.len() {
            let p = net.point(c, [0.0, 0.0]);
            close("warp", h, distance(p, net.point(c, [1.0, 0.0])), 1e-9 * h);
            close("weft", h, distance(p, net.point(c, [0.0, 1.0])), 1e-9 * h);
            close("weft", h, distance(net.point(c, [1.0, 1.0]), net.point(c, [1.0, 0.0])), 1e-9 * h);
            close("surface", 0.0, s.shape().value(&p).0, 1e-7);
        }
    }
}

/// Infinitely fine fishnets satisfy ∂²ω/∂u∂v = -K sin ω. What the net is off by has
/// to vanish with the mesh size.
#[test]
fn nets_obey_the_curvature_equation() {
    for body in [Body::Hemisphere, Body::Ellipsoid, Body::Paraboloid, Body::Saddle, Body::PipeBend, Body::Wave] {
        let s = surface(body);
        let residual = |cells: f64| {
            let net = net(&s, [0.1, 0.2], 25.0, cells, Fabric::Woven);
            let h = net.input().spacing;
            let (mut sum, mut scale) = (0.0, 0.0);
            for c in 0..net.len() {
                let [i, j] = net.number(c);
                let (Some(e), Some(n), Some(ne)) = (net.cell([i + 1, j]), net.cell([i, j + 1]), net.cell([i + 1, j + 1])) else { continue };
                let [e, n, ne, c0] = [e, n, ne, c].map(|c| f64::from(net.shear()[c]));
                let mixed = -(ne - e - n + c0).to_radians() / (h * h);
                let omega = (90.0 - 0.25 * (ne + e + n + c0)).to_radians();
                let k = s.gaussian_curvature(&net.point(c, [1.0, 1.0]));
                sum += (mixed + k * omega.sin()).abs();
                scale += (k * omega.sin()).abs();
            }
            sum / scale
        };
        let (coarse, fine) = (residual(50.0), residual(100.0));
        assert!(coarse < 0.02 && fine < coarse / 3.0, "{body:?} {coarse} {fine}");
    }
}

/// Start in the middle of bodies with two planes of symmetry: four equal quarters.
#[test]
fn net_is_symmetric() {
    use Body::*;
    for body in [Hemisphere, Ellipsoid, Paraboloid, Saddle, Wave, Dome, DoubleDome, Cylinder] {
        let net = net(&surface(body), [0.0; 2], 0.0, 41.0, Fabric::Woven);
        for c in 0..net.len() {
            let [i, j] = net.number(c);
            if let (Some(other), Some(opposite)) = (net.cell([-1 - i, j]), net.cell([-1 - i, -1 - j])) {
                let shear = |c: usize| f64::from(net.shear()[c]);
                close(&format!("{body:?}"), shear(c), -shear(other), 1e-3);
                close(&format!("{body:?}"), shear(c), shear(opposite), 1e-3);
            }
        }
    }
}

#[test]
fn weave_angle_is_kept() {
    let plane = surface(Body::Plane);
    let mut i = input(&plane, [0.0; 2], 10.0, 50.0, Fabric::Woven);
    i.weave_angle = 60.0;
    let f = drape(&i, &plane).unwrap().figures();
    close("shear", 0.0, f.maximum_shear, 1e-5);
    close("deviation", 0.0, f.maximum_deviation, 1e-5);
    close("coverage", 1.0, f.coverage, 1e-3);
    close("thickness", 1.0, f.maximum_thickness_factor, 1e-6);
    close("pattern", plane.area(), f.pattern_area, 100.0);
}

#[test]
fn thickness_follows_shear() {
    let net = net(&surface(Body::Hemisphere), [0.0; 2], 0.0, 60.0, Fabric::Woven);
    for c in 0..net.len() {
        close("thickness", 1.0 / f64::from(net.shear()[c]).to_radians().cos(), net.thickness_factor(c), 1e-6);
    }
    let f = net.figures();
    assert!(f.maximum_thickness_factor > 1.5);
    // The same volume: pattern = sum of area times thickness
    let volume: f64 = (0..net.len()).map(|c| net.area()[c] * net.thickness_factor(c)).sum();
    close("volume", f.pattern_area, volume, 2e-3 * volume);
}

#[test]
fn net_covers_the_body() {
    for body in BODIES {
        for angle in [0.0, 30.0] {
            let coverage = net(&surface(body), [0.0; 2], angle, 60.0, Fabric::Woven).figures().coverage;
            assert!(coverage > 0.98, "{body:?} {angle} {coverage}");
        }
    }
    // From a corner it reaches the opposite one at an angle as well
    let corner = |s: &Surface, angle: f64| net(s, [1.0; 2], angle, 60.0, Fabric::Woven).figures().coverage;
    let cylinder = Body::Cylinder.surface(&[300.0, 100.0, 90.0]).unwrap();
    for angle in [0.0, 20.0, 45.0] {
        assert!(corner(&surface(Body::Plane), angle) > 0.98);
    }
    for angle in [0.0, 20.0] {
        assert!(corner(&cylinder, angle) > 0.98);
    }
    // The limit of the method: at 45° the start line would need to reach further
    // than the closed cylinder allows without overlap
    let coverage = corner(&cylinder, 45.0);
    assert!(coverage > 0.94 && coverage < 0.98, "{coverage}");
}

// ---- Unidirectional -------------------------------------------------------

/// On the sphere the parallels to a great circle are circles of latitude. With
/// latitude n and the length s along it the arc length is s cos n, so the shear
/// angle is tan γ = -s sin n.
#[test]
fn unidirectional_ply_on_the_sphere() {
    let error = |cells: f64| {
        let net = net(&surface(Body::Hemisphere), [0.0; 2], 0.0, cells, Fabric::Unidirectional);
        close("coverage", 1.0, net.figures().coverage, 0.02);
        let h = net.input().spacing / 100.0;
        (0..net.len()).fold(0.0, |error: f64, c| {
            let [s, n] = net.number(c).map(|k| (f64::from(k) + 0.5) * h);
            error.max((f64::from(net.shear()[c]) - (-s * n.sin()).atan().to_degrees()).abs())
        })
    };
    let (coarse, fine) = (error(50.0), error(100.0));
    assert!(coarse < 0.1 && fine < coarse / 3.0, "{coarse} {fine}");
}

/// Simple shear keeps the area and the distance of the fibres.
#[test]
fn unidirectional_ply_keeps_its_area() {
    for body in BODIES {
        let net = net(&surface(body), [0.1; 2], 15.0, 60.0, Fabric::Unidirectional);
        let f = net.figures();
        assert!(f.coverage > 0.6, "{body:?} {}", f.coverage);
        close(&format!("{body:?}"), f.covered_area, f.pattern_area, 0.02 * f.covered_area);
        assert_eq!(1.0, f.maximum_thickness_factor);
        assert!(net.weft_deviation()[0].is_nan());
    }
}

// ---- Drawing --------------------------------------------------------------

#[test]
fn triangles_and_yarns_show_the_net() {
    for (body, fabric) in [(Body::Hemisphere, Fabric::Woven), (Body::Dome, Fabric::Woven), (Body::Saddle, Fabric::Unidirectional)] {
        let s = surface(body);
        let net = net(&s, [0.1, 0.0], 20.0, 50.0, fabric);
        let t = net.triangles();
        assert_eq!(t.positions.len(), 3 * t.cells.len());
        assert_eq!(t.normals.len(), 3 * t.cells.len());
        assert_eq!(t.pattern.len(), 2 * t.cells.len());
        // The triangles add up to the area, in space and in the pattern
        let f = net.figures();
        let (mut area, mut flat) = (0.0, 0.0);
        for k in (0..t.cells.len()).step_by(3) {
            let p = [k, k + 1, k + 2].map(|k| [0, 1, 2].map(|d| f64::from(t.positions[3 * k + d])));
            area += 0.5 * norm(&super::surface::cross(&minus(&p[1], &p[0]), &minus(&p[2], &p[0])));
            let q = [k, k + 1, k + 2].map(|k| [f64::from(t.pattern[2 * k]), f64::from(t.pattern[2 * k + 1])]);
            flat += 0.5 * ((q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0])).abs();
        }
        close(&format!("{body:?} area"), f.covered_area, area, 2e-3 * area);
        close(&format!("{body:?} pattern"), f.pattern_area, flat, 2e-3 * flat);

        let step = net.yarn_step();
        let yarns = net.yarns(step);
        assert_eq!(yarns.positions.len(), 6 * yarns.start.len());
        assert_eq!(yarns.pattern.len(), 4 * yarns.start.len());
        assert!(yarns.start.contains(&1) && yarns.start.contains(&0));
        for p in yarns.pattern.as_chunks::<4>().0 {
            // Warp yarns are straight in the pattern of a fabric
            let length = f64::from(p[2] - p[0]).hypot(f64::from(p[3] - p[1]));
            assert!(length > 0.0 && length < 1.5 * net.input().spacing, "{length}");
        }
        assert_eq!(net.colors(DrapingQuantity::Shear, 40.0).len(), net.len());
    }
}

#[test]
fn cells_and_body_can_be_shown() {
    let s = surface(Body::Dome);
    let net = net(&s, [0.1, 0.0], 20.0, 50.0, Fabric::Unidirectional);
    let cell = net.describe(7, &s);
    assert_eq!((cell.index, cell.weft_deviation), (7, None));
    let p = s.point(cell.coordinates[0], cell.coordinates[1]);
    // The middle of a cell lies a little under the curved body
    assert!(norm(&minus(&p, &cell.point)) < 0.5 * net.input().spacing);

    let mesh = s.mesh(48);
    assert_eq!((mesh.positions.len(), mesh.normals.len(), mesh.indices.len()), (3 * 49 * 49, 3 * 49 * 49, 6 * 48 * 48));
    assert!(mesh.indices.iter().all(|i| *i < 49 * 49));
}

#[test]
fn colours_are_those_of_the_java_version() {
    let s = surface(Body::Hemisphere);
    let net = net(&s, [0.0; 2], 0.0, 60.0, Fabric::Unidirectional);
    // No weft: grey
    assert!(net.colors(DrapingQuantity::Weft, 10.0).iter().all(|c| *c == [0xB8, 0xBC, 0xC0]));
    let shear = net.colors(DrapingQuantity::Shear, 0.0);
    assert!(shear.iter().all(|c| c[0] > c[2]), "all above the locking angle: orange");
}

// ---- Robustness -----------------------------------------------------------

#[test]
fn extreme_input_ends_cleanly() {
    let mut random = Random(20261229);
    for body in BODIES {
        for k in 0..120 {
            let v: Vec<f64> = body
                .parameters()
                .iter()
                .map(|p| match random.below(4) {
                    0 => p.minimum,
                    1 => p.maximum,
                    _ => p.minimum + random.next() * (p.maximum - p.minimum),
                })
                .collect();
            let s = body.surface(&v).unwrap();
            let start = [0, 1].map(|_| if random.below(3) == 0 { if random.below(2) == 0 { 1.0 } else { -1.0 } } else { 2.0 * random.next() - 1.0 });
            let largest = maximum_spacing(&s);
            let spacing = if k % 30 == 0 { minimum_spacing(&s) } else { largest * (1.0 - 0.8 * random.next()) };
            let input = DrapingInput {
                body,
                dimensions: v,
                start_u: start[0],
                start_v: start[1],
                warp_angle: 360.0 * random.next() - 180.0,
                weave_angle: 30.0 + 120.0 * random.next(),
                spacing: spacing.max(minimum_spacing(&s)),
                fabric: if k % 2 == 0 { Fabric::Woven } else { Fabric::Unidirectional },
                start_line: if k / 2 % 2 == 0 { StartLine::Geodesic } else { StartLine::Section },
            };
            check(&s, &drape(&input, &s).unwrap());
        }
    }
}

fn check(s: &Surface, net: &DrapedNet) {
    let message = format!("{:?}", net.input());
    let woven = net.input().fabric == Fabric::Woven;
    for c in 0..net.len() {
        let p = net.point(c, [0.5; 2]);
        let all = p.iter().sum::<f64>() + f64::from(net.shear()[c] + net.warp_deviation()[c]) + net.area()[c] + net.thickness_factor(c) + net.pattern_point(c, [1.0; 2])[0];
        assert!(all.is_finite() && net.shear()[c].abs() < 140.0, "{message}");
        assert!(net.weft_deviation()[c].is_finite() == woven, "{message}");
    }
    let f = net.figures();
    assert!((f.maximum_shear + f.mean_shear + f.mean_deviation + f.maximum_thickness_factor + f.coverage).is_finite(), "{message}");
    assert!(f.shares_above.windows(2).all(|p| p[0] >= p[1]) && f.shares_above[0] <= 1.0 + 1e-9, "{message}");
    // No fabric lies double, except a little where the cells are coarse for a tight
    // curve - in eLamX as well, see the last case of the golden data
    let limit = if s.size() / net.input().spacing > 30.0 && net.input().spacing < 0.3 * s.smallest_radius() { 1.05 } else { 1.3 };
    assert!(f.covered_area < limit * f.body_area, "{} {message}", f.covered_area / f.body_area);
    let t = net.triangles();
    assert!(t.positions.iter().chain(&t.normals).chain(&t.pattern).all(|v| v.is_finite()), "{message}");
    net.yarns(net.yarn_step());
    if !net.is_empty() && woven {
        let c = net.len() / 2;
        let outline = net.outline(c);
        let middle = [0, 1].map(|d| outline.iter().map(|p| p[d]).sum::<f64>() / outline.len() as f64);
        let [x, y] = net.pattern_point(c, middle);
        assert_eq!(net.find_cell(x, y), Some(c), "{message}");
    }
}

#[test]
fn raw_data_fills_its_axes() {
    let s = surface(Body::Dome);
    for fabric in [Fabric::Woven, Fabric::Unidirectional] {
        let net = net(&s, [0.2, 0.0], 0.0, 30.0, fabric);
        let raw = raw_data("draping", &net, &Default::default());
        assert!(raw.quantities.iter().all(|q| q.id.starts_with("draping.")));
        assert_eq!(raw.quantities.len(), 5);
    }
}

#[test]
fn wrap_keeps_the_direction() {
    for (angle, expected) in [(175.0, -5.0), (-90.0, 90.0), (-135.0, 45.0), (360.0, 0.0)] {
        close("wrap", expected, super::net::wrap(angle), 1e-12);
    }
}
