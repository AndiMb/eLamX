//! Surfaces given by an equation F(x, y, z) = 0, and the part of each that is
//! the body.
//! Reference: eLamX2/Draping/src/de/elamx/draping/
//! {Surface,Tube,Bend,Ellipsoid,HeightField}.java

use std::cell::OnceCell;
use std::f64::consts::{FRAC_PI_2, PI};

pub type Vec3 = [f64; 3];

/// Steps each way for the numerical area.
const AREA_STEPS: usize = 120;

pub fn dot(a: &Vec3, b: &Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn minus(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn norm(a: &Vec3) -> f64 {
    dot(a, a).sqrt()
}

/// The part of r at right angles to n, at length 1. Where r points along n, the
/// negative z axis takes its place.
pub fn project(r: &Vec3, n: &Vec3) -> Vec3 {
    let s = dot(r, n);
    let mut p = [r[0] - s * n[0], r[1] - s * n[1], r[2] - s * n[2]];
    let mut l = norm(&p);
    if l < 1.0e-6 {
        p = [n[2] * n[0], n[2] * n[1], n[2] * n[2] - 1.0];
        l = norm(&p);
    }
    p.map(|v| v / l)
}

pub trait Shape {
    /// F and its gradient.
    fn value(&self, p: &Vec3) -> (f64, Vec3);
    /// Second derivatives xx, yy, zz, xy, xz, yz.
    fn hessian(&self, p: &Vec3) -> [f64; 6];
    /// Distance to the edge of the body in mm, roughly; continuous, positive inside.
    fn margin(&self, p: &Vec3) -> f64;
    /// Whether meshes may still be laid here, beyond the edge as well. `reach`:
    /// how far beyond, 0.5 for a start in the middle, 1 for one at the edge.
    fn is_usable(&self, p: &Vec3, reach: f64) -> bool;
    /// Maps the square [-1, 1]² onto the body, (0, 0) to its middle.
    fn point(&self, u: f64, v: f64) -> Vec3;
    /// The reverse of `point`; points beyond the body come to its edge.
    fn coordinates(&self, p: &Vec3) -> [f64; 2];
    /// Largest dimension in mm, measured along the surface.
    fn size(&self) -> f64;
    /// Radius of the narrowest place in mm; coarser meshes would not show the body.
    fn smallest_radius(&self) -> f64 {
        self.size()
    }
    /// The direction whose projection on the surface angles are measured from.
    fn reference(&self, _p: &Vec3) -> Vec3 {
        [1.0, 0.0, 0.0]
    }
}

/// Triangles of a body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyMesh {
    /// x, y, z of each point.
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    /// Three points to a triangle.
    pub indices: Vec<u32>,
}

pub struct Surface {
    shape: Box<dyn Shape>,
    area: OnceCell<f64>,
}

impl Surface {
    pub fn new(shape: Box<dyn Shape>) -> Surface {
        Surface { shape, area: OnceCell::new() }
    }

    pub fn shape(&self) -> &dyn Shape {
        &*self.shape
    }

    pub fn point(&self, u: f64, v: f64) -> Vec3 {
        self.shape.point(u, v)
    }

    pub fn coordinates(&self, p: &Vec3) -> [f64; 2] {
        self.shape.coordinates(p)
    }

    pub fn size(&self) -> f64 {
        self.shape.size()
    }

    pub fn smallest_radius(&self) -> f64 {
        self.shape.smallest_radius()
    }

    /// Outer normal of length 1.
    pub fn normal(&self, p: &Vec3) -> Vec3 {
        let (_, g) = self.shape.value(p);
        let l = norm(&g);
        g.map(|v| v / l)
    }

    /// The x axis projected onto the surface, on the pipe bend the direction of
    /// the pipe.
    pub fn reference_direction(&self, p: &Vec3) -> Vec3 {
        project(&self.shape.reference(p), &self.normal(p))
    }

    /// Of an implicit surface: ∇F · adj(H) · ∇F / |∇F|⁴, 1/mm². It jumps where a
    /// fillet begins.
    pub fn gaussian_curvature(&self, p: &Vec3) -> f64 {
        let (_, g) = self.shape.value(p);
        let h = self.shape.hessian(p);
        let (xx, yy, zz) = (h[1] * h[2] - h[5] * h[5], h[0] * h[2] - h[4] * h[4], h[0] * h[1] - h[3] * h[3]);
        let (xy, xz, yz) = (h[4] * h[5] - h[3] * h[2], h[3] * h[5] - h[4] * h[1], h[3] * h[4] - h[5] * h[0]);
        let s = dot(&g, &g);
        (g[0] * g[0] * xx + g[1] * g[1] * yy + g[2] * g[2] * zz + 2.0 * (g[0] * g[1] * xy + g[0] * g[2] * xz + g[1] * g[2] * yz)) / (s * s)
    }

    /// The body to draw under the net, `steps` cells each way. It lies a little
    /// deeper than it is, or it would show through the flat cells.
    pub fn mesh(&self, steps: usize) -> BodyMesh {
        const SINK: f64 = 0.006;
        let n = steps.clamp(1, 400);
        let mut mesh = BodyMesh::default();
        for (i, j) in (0..=n).flat_map(|i| (0..=n).map(move |j| (i, j))) {
            let p = self.point(2.0 * i as f64 / n as f64 - 1.0, 2.0 * j as f64 / n as f64 - 1.0);
            let normal = self.normal(&p);
            for (p, normal) in p.iter().zip(normal) {
                mesh.positions.push((p - SINK * self.size() * normal) as f32);
                mesh.normals.push(normal as f32);
            }
            if i < n && j < n {
                let a = (i * (n + 1) + j) as u32;
                let across = n as u32 + 1;
                mesh.indices.extend([a, a + across, a + across + 1, a, a + across + 1, a + 1]);
            }
        }
        mesh
    }

    /// Area of the body, mm². Worked out once.
    pub fn area(&self) -> f64 {
        *self.area.get_or_init(|| {
            let n = AREA_STEPS;
            let at = |i: usize| 2.0 * i as f64 / n as f64 - 1.0;
            let row = |i: usize| (0..=n).map(|j| self.point(at(i), at(j))).collect::<Vec<_>>();
            let mut sum = 0.0;
            let mut last = row(0);
            for i in 1..=n {
                let next = row(i);
                for j in 0..n {
                    let c = cross(&minus(&next[j + 1], &last[j]), &minus(&last[j + 1], &next[j]));
                    sum += 0.5 * norm(&c);
                }
                last = next;
            }
            sum
        })
    }
}

/// Maps the square onto the unit circle by shortening every ray from the middle.
fn to_disc(u: f64, v: f64) -> [f64; 2] {
    let l = u.hypot(v);
    let r = u.abs().max(v.abs());
    if l == 0.0 {
        [0.0, 0.0]
    } else {
        [r * u / l, r * v / l]
    }
}

fn to_square(x: f64, y: f64) -> [f64; 2] {
    let m = x.abs().max(y.abs());
    let f = if m == 0.0 { 0.0 } else { x.hypot(y).min(1.0) / m };
    [f * x, f * y]
}

fn clamp(value: f64) -> f64 {
    value.clamp(-1.0, 1.0)
}

/// Cylinder or cone around the x axis, cut off along it.
pub struct Tube {
    /// Half the length.
    a: f64,
    r0: f64,
    /// Growth of the radius per length.
    k: f64,
    /// Half the opening angle of the part.
    half: f64,
    /// Height of the axis above z = 0.
    axis: f64,
    scale: f64,
}

impl Tube {
    pub fn new(length: f64, radius_start: f64, radius_end: f64, sector: f64) -> Tube {
        let r0 = (radius_start + radius_end) / 2.0;
        let k = (radius_end - radius_start) / length;
        let half = sector.to_radians() / 2.0;
        let c = half.cos();
        let axis = -c * if c > 0.0 { radius_start.min(radius_end) } else { radius_start.max(radius_end) };
        Tube { a: length / 2.0, r0, k, half, axis, scale: 0.5 / (r0 * (1.0 + k * k).sqrt()) }
    }

    fn turn(&self, p: &Vec3) -> f64 {
        p[1].atan2(p[2] - self.axis)
    }
}

impl Shape for Tube {
    fn value(&self, p: &Vec3) -> (f64, Vec3) {
        let (r, w) = (self.r0 + self.k * p[0], p[2] - self.axis);
        let s = self.scale;
        (s * (p[1] * p[1] + w * w - r * r), [-2.0 * s * self.k * r, 2.0 * s * p[1], 2.0 * s * w])
    }

    fn hessian(&self, _: &Vec3) -> [f64; 6] {
        let s = 2.0 * self.scale;
        [-s * self.k * self.k, s, s, 0.0, 0.0, 0.0]
    }

    fn margin(&self, p: &Vec3) -> f64 {
        (self.a - p[0].abs()).min((self.r0 + self.k * p[0]) * (self.half - self.turn(p).abs()))
    }

    fn is_usable(&self, p: &Vec3, reach: f64) -> bool {
        let r = self.r0 + self.k * p[0];
        let beyond = reach * self.a.max(self.half * self.r0);
        // A gap stays below, so that the net does not run round the body more than once
        let limit = (self.half + beyond / self.r0).min((self.half + PI) / 2.0);
        r > 0.05 * self.r0 && p[0].abs() < self.a + beyond && self.turn(p).abs() < limit
    }

    fn point(&self, u: f64, v: f64) -> Vec3 {
        let (x, t) = (self.a * clamp(u), self.half * clamp(v));
        let r = self.r0 + self.k * x;
        [x, r * t.sin(), self.axis + r * t.cos()]
    }

    fn coordinates(&self, p: &Vec3) -> [f64; 2] {
        [clamp(p[0] / self.a), clamp(self.turn(p) / self.half)]
    }

    fn size(&self) -> f64 {
        2.0 * (self.a * (1.0 + self.k * self.k).sqrt()).max(self.half * (self.r0 + self.k.abs() * self.a))
    }

    fn smallest_radius(&self) -> f64 {
        self.r0 - self.k.abs() * self.a
    }
}

/// Upper half of a bent pipe; the bend lies in the plane z = 0.
pub struct Bend {
    /// Radius of the pipe's axis.
    axis: f64,
    r: f64,
    /// Half the angle of the bend.
    half: f64,
}

impl Bend {
    pub fn new(axis_radius: f64, pipe_radius: f64, sector: f64) -> Bend {
        Bend { axis: axis_radius, r: pipe_radius, half: sector.to_radians() / 2.0 }
    }

    /// Distance from the axis of the bend, away from zero.
    fn rho(&self, x: f64, w: f64) -> f64 {
        x.hypot(w).max(1.0e-9 * self.axis)
    }
}

impl Shape for Bend {
    fn value(&self, p: &Vec3) -> (f64, Vec3) {
        let (r, w) = (self.r, p[1] + self.axis);
        let rho = self.rho(p[0], w);
        let d = rho - self.axis;
        ((d * d + p[2] * p[2] - r * r) / (2.0 * r), [d * p[0] / (rho * r), d * w / (rho * r), p[2] / r])
    }

    fn hessian(&self, p: &Vec3) -> [f64; 6] {
        let (r, w) = (self.r, p[1] + self.axis);
        let rho = self.rho(p[0], w);
        let (c, s) = (p[0] / rho, w / rho);
        let t = (rho - self.axis) / rho;
        [(c * c + t * s * s) / r, (s * s + t * c * c) / r, 1.0 / r, (1.0 - t) * c * s / r, 0.0, 0.0]
    }

    fn reference(&self, p: &Vec3) -> Vec3 {
        let w = p[1] + self.axis;
        let rho = self.rho(p[0], w);
        [w / rho, -p[0] / rho, 0.0]
    }

    fn margin(&self, p: &Vec3) -> f64 {
        p[2].min(self.axis * (self.half - p[0].atan2(p[1] + self.axis).abs()))
    }

    fn is_usable(&self, p: &Vec3, _reach: f64) -> bool {
        let limit = (self.half + 2.0 * self.r / self.axis).min((self.half + PI) / 2.0);
        p[2] > -0.7 * self.r && p[0].atan2(p[1] + self.axis).abs() < limit
    }

    fn point(&self, u: f64, v: f64) -> Vec3 {
        let (f, t) = (self.half * clamp(u), FRAC_PI_2 * (1.0 - clamp(v)));
        let rho = self.axis + self.r * t.cos();
        [rho * f.sin(), rho * f.cos() - self.axis, self.r * t.sin()]
    }

    fn coordinates(&self, p: &Vec3) -> [f64; 2] {
        let w = p[1] + self.axis;
        [clamp(p[0].atan2(w) / self.half), clamp(1.0 - p[2].atan2(p[0].hypot(w) - self.axis) / FRAC_PI_2)]
    }

    fn size(&self) -> f64 {
        (2.0 * self.half * (self.axis + self.r)).max(PI * self.r)
    }

    fn smallest_radius(&self) -> f64 {
        self.r
    }
}

/// Ellipsoid above the plane z = 0.
pub struct Ellipsoid {
    axes: Vec3,
    /// Height of the cut above the centre over the upright semi-axis.
    cut: f64,
    scale: f64,
}

impl Ellipsoid {
    pub fn new(a: f64, b: f64, c: f64, cut: f64) -> Ellipsoid {
        Ellipsoid { axes: [a, b, c], cut, scale: a.min(b).min(c) / 2.0 }
    }
}

impl Shape for Ellipsoid {
    fn value(&self, p: &Vec3) -> (f64, Vec3) {
        let ([a, b, c], s) = (self.axes, self.scale);
        let w = p[2] + self.cut * c;
        let f = (p[0] / a) * (p[0] / a) + (p[1] / b) * (p[1] / b) + (w / c) * (w / c) - 1.0;
        (s * f, [2.0 * s * p[0] / (a * a), 2.0 * s * p[1] / (b * b), 2.0 * s * w / (c * c)])
    }

    fn hessian(&self, _: &Vec3) -> [f64; 6] {
        let [x, y, z] = self.axes.map(|a| 2.0 * self.scale / (a * a));
        [x, y, z, 0.0, 0.0, 0.0]
    }

    fn margin(&self, p: &Vec3) -> f64 {
        p[2]
    }

    fn is_usable(&self, p: &Vec3, _reach: f64) -> bool {
        let c = self.axes[2];
        p[2] > -0.6 * c && p[2] + self.cut * c > -0.95 * c
    }

    fn point(&self, u: f64, v: f64) -> Vec3 {
        let [a, b, c] = self.axes;
        let d = to_disc(clamp(u), clamp(v));
        let r = d[0].hypot(d[1]);
        let t = r * self.cut.acos();
        let s = if r == 0.0 { 0.0 } else { t.sin() / r };
        [a * s * d[0], b * s * d[1], c * (t.cos() - self.cut)]
    }

    fn coordinates(&self, p: &Vec3) -> [f64; 2] {
        let [a, b, c] = self.axes;
        let (x, y) = (p[0] / a, p[1] / b);
        let s = x.hypot(y);
        let r = clamp(p[2] / c + self.cut).acos() / self.cut.acos();
        if s == 0.0 {
            [0.0, 0.0]
        } else {
            to_square(r * x / s, r * y / s)
        }
    }

    fn size(&self) -> f64 {
        let [a, b, c] = self.axes;
        2.0 * self.cut.acos() * a.max(b).max(c)
    }

    fn smallest_radius(&self) -> f64 {
        2.0 * self.scale
    }
}

/// z over the plane.
pub enum Height {
    Plane,
    /// z = H (1 - r²/R²)
    Paraboloid { height: f64, c: f64 },
    /// z = x²/(2 Rx) - y²/(2 Ry), with the lowest point at z = 0
    Saddle { cx: f64, cy: f64, offset: f64 },
    /// z = A (1 + cos(2πx/λx) cos(2πy/λy))
    Wave { amplitude: f64, kx: f64, ky: f64 },
    Dome(Dome),
}

/// One or two spherical caps that run into a flat flange through a fillet.
///
/// The meridian is made of two arcs with a common tangent at the wall angle α.
/// Two caps a and b are joined by the smooth maximum
/// (a + b + √((a - b)² + k²) - k) / 2, which leaves a saddle between them that
/// gets softer with k. It lowers the caps, so the height is stretched back to
/// that of a single one.
pub struct Dome {
    radius: f64,
    fillet: f64,
    top: f64,
    inner: f64,
    outer: f64,
    /// Half the distance of two caps, 0 for one.
    center: f64,
    blend: f64,
    stretch: f64,
}

impl Dome {
    fn merge(&self, a: f64, b: f64) -> f64 {
        0.5 * (a + b + ((a - b) * (a - b) + self.blend * self.blend).sqrt() - self.blend)
    }

    fn single(&self, x: f64, y: f64) -> [f64; 6] {
        // Faster than hypot, and nothing here can overflow
        let r = (x * x + y * y).sqrt();
        if r >= self.outer {
            return [0.0; 6];
        }
        // f'(r)/r and f''(r)
        let (height, slope, second);
        if r < self.inner {
            let w = (self.radius * self.radius - r * r).sqrt();
            height = w + self.top - self.radius;
            slope = -1.0 / w;
            second = -self.radius * self.radius / (w * w * w);
        } else {
            let t = self.outer - r;
            let w = (self.fillet * self.fillet - t * t).sqrt();
            height = self.fillet - w;
            slope = -t / (w * r);
            second = self.fillet * self.fillet / (w * w * w);
        }
        let q = if r == 0.0 { 0.0 } else { (second - slope) / (r * r) };
        [height, slope * x, slope * y, slope + q * x * x, q * x * y, slope + q * y * y]
    }

    fn height(&self, x: f64, y: f64) -> [f64; 6] {
        if self.center == 0.0 {
            return self.single(x, y);
        }
        let (a, b) = (self.single(x - self.center, y), self.single(x + self.center, y));
        let k = self.blend;
        let t = a[0] - b[0];
        let s = (t * t + k * k).sqrt();
        let (wa, wb, c) = (0.5 * (1.0 + t / s), 0.5 * (1.0 - t / s), 0.5 * k * k / (s * s * s));
        let (tx, ty) = (a[1] - b[1], a[2] - b[2]);
        let mix = |i: usize| wa * a[i] + wb * b[i];
        [self.merge(a[0], b[0]), mix(1), mix(2), mix(3) + c * tx * tx, mix(4) + c * tx * ty, mix(5) + c * ty * ty].map(|v| v * self.stretch)
    }
}

/// A surface z = f(x, y) over a rectangle or a circle.
pub struct Field {
    /// Half the sides; both the radius for a circle.
    a: f64,
    b: f64,
    disc: bool,
    height: Height,
}

impl Field {
    pub fn new(a: f64, b: f64, disc: bool, height: Height) -> Field {
        Field { a, b, disc, height }
    }

    /// * `wall_angle` - steepest slope of the wall, degrees
    /// * `distance` - of the two caps, 0 for a single one
    /// * `blend` - k of the saddle between two caps
    /// * `flange` - its width around the fillet
    pub fn dome(radius: f64, fillet: f64, wall_angle: f64, distance: f64, blend: f64, flange: f64) -> Field {
        let (s, c) = wall_angle.to_radians().sin_cos();
        let outer = (radius + fillet) * s;
        let top = (radius + fillet) * (1.0 - c);
        let mut dome = Dome { radius, fillet, top, inner: radius * s, outer, center: distance / 2.0, blend, stretch: 1.0 };
        if distance > 0.0 {
            // Height above one cap, to which the other still adds a little
            dome.stretch = top / dome.merge(top, dome.single(distance, 0.0)[0]);
        }
        Field::new(outer + distance / 2.0 + flange, outer + flange, false, Height::Dome(dome))
    }

    /// f, fx, fy, fxx, fxy, fyy
    fn height(&self, x: f64, y: f64) -> [f64; 6] {
        match &self.height {
            Height::Plane => [0.0; 6],
            Height::Paraboloid { height, c } => [height - c * (x * x + y * y), -2.0 * c * x, -2.0 * c * y, -2.0 * c, 0.0, -2.0 * c],
            Height::Saddle { cx, cy, offset } => [offset + (cx * x * x - cy * y * y) / 2.0, cx * x, -cy * y, *cx, 0.0, -cy],
            Height::Wave { amplitude: a, kx, ky } => {
                let ((sx, cx), (sy, cy)) = ((kx * x).sin_cos(), (ky * y).sin_cos());
                [a * (1.0 + cx * cy), -a * kx * sx * cy, -a * ky * cx * sy, -a * kx * kx * cx * cy, a * kx * ky * sx * sy, -a * ky * ky * cx * cy]
            }
            Height::Dome(dome) => dome.height(x, y),
        }
    }
}

impl Shape for Field {
    fn value(&self, p: &Vec3) -> (f64, Vec3) {
        let d = self.height(p[0], p[1]);
        (p[2] - d[0], [-d[1], -d[2], 1.0])
    }

    fn hessian(&self, p: &Vec3) -> [f64; 6] {
        let d = self.height(p[0], p[1]);
        [-d[3], -d[5], 0.0, -d[4], 0.0, 0.0]
    }

    fn margin(&self, p: &Vec3) -> f64 {
        if self.disc {
            self.a - (p[0] * p[0] + p[1] * p[1]).sqrt()
        } else {
            (self.a - p[0].abs()).min(self.b - p[1].abs())
        }
    }

    fn is_usable(&self, p: &Vec3, reach: f64) -> bool {
        self.margin(p) > -reach * self.a.max(self.b)
    }

    fn point(&self, u: f64, v: f64) -> Vec3 {
        let [u, v] = if self.disc { to_disc(clamp(u), clamp(v)) } else { [clamp(u), clamp(v)] };
        let (x, y) = (self.a * u, self.b * v);
        [x, y, self.height(x, y)[0]]
    }

    fn coordinates(&self, p: &Vec3) -> [f64; 2] {
        if self.disc {
            to_square(p[0] / self.a, p[1] / self.a)
        } else {
            [clamp(p[0] / self.a), clamp(p[1] / self.b)]
        }
    }

    fn size(&self) -> f64 {
        2.0 * self.a.max(self.b)
    }
}
