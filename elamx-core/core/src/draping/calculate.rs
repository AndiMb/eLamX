//! Lays the net: node by node from the start point outwards.
//! Reference: eLamX2/Draping/src/de/elamx/draping/DrapingCalculator.java

use super::net::{DrapedNet, Lattice};
use super::surface::{cross, dot, minus, norm, project, Shape, Surface, Vec3};
use super::{DrapingError, DrapingInput, Fabric, StartLine};
use std::f64::consts::PI;

/// The net ends below this angle between the yarns, or above 180° less this.
/// Every fabric locks long before.
const MIN_FIBRE_ANGLE: f64 = 10.0 * PI / 180.0;
/// A ply ends where a cell is compressed along the fibre to this part.
const MIN_STRETCH: f64 = 0.17;
/// No more cells in one direction than this multiple of the size of the body.
const MAX_REACH: f64 = 2.0;
/// Nodes lie on top of each other when they are closer than this multiple of the
/// mesh size ...
const OVERLAP: f64 = 0.75;
/// ... and more than this many cells apart in the fabric.
const OVERLAP_DISTANCE: usize = 8;
const NOTHING: u32 = u32::MAX;

/// Lays the net on a surface made with `input.body.surface(&input.dimensions)`.
/// Always comes to an end; where no cell fits any more the net stops.
pub fn drape(input: &DrapingInput, surface: &Surface) -> Result<DrapedNet, DrapingError> {
    input.check(surface)?;
    let limit = (MAX_REACH * surface.size() / input.spacing).ceil() as usize;
    let reach = 0.5 + 0.5 * input.start_u.abs().max(input.start_v.abs());
    let tracer = Tracer { shape: surface.shape(), h: input.spacing, reach, limit };
    let start = surface.point(input.start_u, input.start_v);
    let normal = surface.normal(&start);
    let reference = surface.reference_direction(&start);
    let warp = rotate(&reference, &normal, input.warp_angle);
    let section = input.start_line == StartLine::Section;
    let origin = (start, normal);
    let lattice = match input.fabric {
        Fabric::Woven => {
            let weft = rotate(&reference, &normal, input.warp_angle + input.weave_angle);
            weave(&tracer, origin, [warp, weft], section)
        }
        Fabric::Unidirectional => lay_unidirectional(&tracer, origin, warp, section),
    };
    Ok(DrapedNet::new(input.clone(), surface, lattice))
}

/// A point of the surface and the normal there.
type Node = (Vec3, Vec3);

fn rotate(t: &Vec3, n: &Vec3, degrees: f64) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    let b = cross(n, t);
    [0, 1, 2].map(|k| c * t[k] + s * b[k])
}

/// Sine and cosine of an angle turned on by `d`. The steps are mostly small, and
/// the functions themselves take most of the time in a browser.
fn turn(s: f64, c: f64, d: f64) -> (f64, f64) {
    let (sd, cd) = if d.abs() < 0.02 {
        let q = d * d;
        // The next terms are below 1e-17
        (d * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0))), 1.0 - q / 2.0 * (1.0 - q / 12.0 * (1.0 - q / 30.0 * (1.0 - q / 56.0))))
    } else {
        d.sin_cos()
    };
    (s * cd + c * sd, c * cd - s * sd)
}

/// A circle m + r (cos φ e + sin φ q).
struct Circle {
    m: Vec3,
    e: Vec3,
    q: Vec3,
    r: f64,
}

struct Tracer<'a> {
    shape: &'a dyn Shape,
    h: f64,
    reach: f64,
    limit: usize,
}

impl Tracer<'_> {
    fn usable(&self, p: &Vec3) -> bool {
        self.shape.is_usable(p, self.reach)
    }

    /// Where the circle meets the surface closest to φ = 0, between -100° and
    /// 100°, with that φ.
    fn intersect(&self, circle: &Circle, guess: f64) -> Option<(f64, Node)> {
        let Circle { m, e, q, r } = circle;
        let mut phi = guess;
        let (mut sin, mut cos) = phi.sin_cos();
        for _ in 0..12 {
            let (s, c) = (r * sin, r * cos);
            let (f, g) = self.shape.value(&[0, 1, 2].map(|k| m[k] + c * e[k] + s * q[k]));
            let slope = dot(&g, &[0, 1, 2].map(|k| c * q[k] - s * e[k]));
            let step = f / slope;
            phi -= step;
            if !(phi.abs() < 1.2) {
                break;
            }
            (sin, cos) = turn(sin, cos, -step);
            // It converges quadratically: the next step would be below 1e-11
            if step.abs() < 1.0e-6 {
                return self.node(circle, r * sin, r * cos).map(|node| (phi, node));
            }
        }
        self.search(circle)
    }

    /// Slow but sure: the first change of sign from φ = 0 to both sides, then
    /// bisection.
    fn search(&self, circle: &Circle) -> Option<(f64, Node)> {
        const STEPS: usize = 20;
        let width = 100f64.to_radians() / STEPS as f64;
        let on = |phi: f64| {
            let (s, c) = phi.sin_cos();
            let (s, c) = (circle.r * s, circle.r * c);
            self.shape.value(&[0, 1, 2].map(|k| circle.m[k] + c * circle.e[k] + s * circle.q[k])).0
        };
        let mut up = on(0.0);
        let mut down = up;
        for k in 1..=STEPS {
            let (inner, outer) = ((k - 1) as f64 * width, k as f64 * width);
            let (a, b) = (on(outer), on(-outer));
            let above = up * a <= 0.0;
            if above || down * b <= 0.0 {
                let (mut from, mut to, mut value) = if above { (inner, outer, up) } else { (-inner, -outer, down) };
                for _ in 0..48 {
                    let middle = 0.5 * (from + to);
                    let f = on(middle);
                    if value * f <= 0.0 {
                        to = middle;
                    } else {
                        from = middle;
                        value = f;
                    }
                }
                return self.at(circle, 0.5 * (from + to));
            }
            (up, down) = (a, b);
        }
        None
    }

    fn at(&self, circle: &Circle, phi: f64) -> Option<(f64, Node)> {
        let (s, c) = phi.sin_cos();
        self.node(circle, circle.r * s, circle.r * c).map(|node| (phi, node))
    }

    fn node(&self, circle: &Circle, s: f64, c: f64) -> Option<Node> {
        let p = [0, 1, 2].map(|k| circle.m[k] + c * circle.e[k] + s * circle.q[k]);
        let (_, g) = self.shape.value(&p);
        let l = norm(&g);
        (l > 0.0 && (l + p[0] + p[1] + p[2]).is_finite()).then(|| (p, g.map(|v| v / l)))
    }

    /// A geodesic line of chords of equal length. Its principal normal is at right
    /// angles to the surface everywhere, so each chord lies in the plane of the
    /// surface normal and the chord before.
    ///
    /// `section` puts the chords into the plane of the normal and the direction at
    /// the start instead.
    fn trace(&self, start: Node, direction: &Vec3, sign: f64, section: bool) -> Vec<Node> {
        let (mut p, mut n) = start;
        let mut t = direction.map(|v| sign * v);
        let across = cross(&n, &t);
        // Second direction of the plane the chord lies in
        let mut q = n;
        let mut line = vec![start];
        let mut angle = 0.0;
        while line.len() <= self.limit {
            let Some((phi, node)) = self.intersect(&Circle { m: p, e: t, q, r: self.h }, angle) else { break };
            if !self.usable(&node.0) {
                break;
            }
            angle = phi;
            t = minus(&node.0, &p);
            (p, n) = node;
            if section {
                let l = norm(&t);
                t = t.map(|v| v / l);
                q = cross(&t, &across);
            } else {
                t = project(&t, &n);
                q = n;
            }
            line.push(node);
        }
        line
    }
}

/// The nodes found so far, and a hash of where they are.
struct Net {
    lattice: Lattice,
    h: f64,
    /// Angle by which the cell at a node tilts out of the plane of its three
    /// other nodes.
    tilt: Vec<f64>,
    heads: Vec<u32>,
    next: Vec<u32>,
}

impl Net {
    fn new(h: f64, left: usize, right: usize, below: usize, above: usize) -> Net {
        let (ni, nj) = (left + right + 1, below + above + 1);
        let n = ni * nj;
        let lattice = Lattice { ni, nj, i0: left, j0: below, nodes: vec![[0.0; 3]; n], normals: vec![[0.0; 3]; n], valid: vec![false; n] };
        // More than one place per node, a power of two
        let size = 2 * (1 << n.max(16).ilog2());
        Net { lattice, h, tilt: vec![0.0; n], heads: vec![NOTHING; size], next: vec![NOTHING; n] }
    }

    /// Takes the node unless a distant part of the net already lies there.
    /// Without this there would be two layers on the back of a body.
    fn put_if_free(&mut self, i: usize, j: usize, (p, g): Node) {
        let size = 2.0 * OVERLAP * self.h;
        let f = p.map(|v| v / size);
        let c = f.map(|v| v.floor() as i32);
        // Within half a cell's width: the eight nearest cells are enough
        let o = [0, 1, 2].map(|k| if f[k] - f64::from(c[k]) > 0.5 { 1 } else { -1 });
        let nj = self.lattice.nj;
        for k in 0..8 {
            let cell = [0, 1, 2].map(|d| if k >> d & 1 == 0 { c[d] } else { c[d].wrapping_add(o[d]) });
            let mut q = self.heads[self.bucket(cell)];
            while q != NOTHING {
                let node = q as usize;
                let d = minus(&self.lattice.nodes[node], &p);
                // The distance first: it rules out most, and the divisions are slow
                if dot(&d, &d) < OVERLAP * OVERLAP * self.h * self.h
                    && (node / nj).abs_diff(i) + (node % nj).abs_diff(j) > OVERLAP_DISTANCE
                    && dot(&self.lattice.normals[node], &g) > 0.0
                {
                    return;
                }
                q = self.next[node];
            }
        }
        let q = self.lattice.index(i, j);
        self.lattice.nodes[q] = p;
        self.lattice.normals[q] = g;
        self.lattice.valid[q] = true;
        let bucket = self.bucket(c);
        self.next[q] = self.heads[bucket];
        self.heads[bucket] = q as u32;
    }

    fn bucket(&self, [x, y, z]: [i32; 3]) -> usize {
        let k = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ z.wrapping_mul(83492791)) as u32;
        (k ^ k >> 15) as usize & (self.heads.len() - 1)
    }

    /// Sets the fourth node of a cell when the three others are there.
    fn close(&mut self, tracer: &Tracer, i: usize, j: usize, si: isize, sj: isize) {
        let l = &self.lattice;
        let (i1, j1) = (i.wrapping_add_signed(-si), j.wrapping_add_signed(-sj));
        let (a, b, c) = (l.index(i1, j), l.index(i, j1), l.index(i1, j1));
        if !l.valid[a] || !l.valid[b] || !l.valid[c] {
            return;
        }
        let (pa, pb, pc) = (&l.nodes[a], &l.nodes[b], &l.nodes[c]);
        let across = minus(pb, pa);
        let m = [0, 1, 2].map(|k| 0.5 * (pa[k] + pb[k]));
        let along = minus(&m, pc);
        let (w, e) = (norm(&across), norm(&along));
        // Angle of the cell at the known corner
        let opening = 2.0 * (0.5 * w).atan2(e);
        if !possible(opening) {
            return;
        }
        let along = along.map(|v| v / e);
        let up = cross(&across, &along).map(|v| v / w);
        let sign = (si * sj) as f64;
        let Some((angle, node)) = tracer.intersect(&Circle { m, e: along, q: up, r: e }, sign * self.tilt[a]) else { return };
        if !tracer.usable(&node.0) {
            return;
        }
        let closed = 2.0 * w.atan2(norm(&minus(&node.0, pc)));
        if possible(closed) {
            let q = l.index(i, j);
            self.tilt[q] = sign * angle;
            self.put_if_free(i, j, node);
        }
    }
}

fn possible(angle: f64) -> bool {
    angle > MIN_FIBRE_ANGLE && angle < PI - MIN_FIBRE_ANGLE
}

fn weave(tracer: &Tracer, start: Node, [warp, weft]: [Vec3; 2], section: bool) -> Lattice {
    let arms = [(&warp, 1.0), (&warp, -1.0), (&weft, 1.0), (&weft, -1.0)].map(|(d, sign)| tracer.trace(start, d, sign, section));
    let mut net = Net::new(tracer.h, arms[1].len() - 1, arms[0].len() - 1, arms[3].len() - 1, arms[2].len() - 1);
    let Lattice { ni, nj, i0, j0, .. } = net.lattice;
    net.put_if_free(i0, j0, start);
    // From the inside out, so that the shorter way counts where two meet
    for level in 1..ni + nj {
        for (a, arm) in arms.iter().enumerate() {
            let Some(node) = arm.get(level) else { continue };
            let sign = if a % 2 == 0 { 1 } else { -1 };
            let at = |distance: usize| {
                let step = sign * distance as isize;
                if a < 2 { (i0.wrapping_add_signed(step), j0) } else { (i0, j0.wrapping_add_signed(step)) }
            };
            let (before, here) = (at(level - 1), at(level));
            if net.lattice.valid[net.lattice.index(before.0, before.1)] {
                net.put_if_free(here.0, here.1, *node);
            }
        }
        for si in [-1isize, 1] {
            for sj in [-1isize, 1] {
                let ci = if si > 0 { ni - 1 - i0 } else { i0 };
                let cj = if sj > 0 { nj - 1 - j0 } else { j0 };
                for i in level.saturating_sub(cj).max(1)..=ci.min(level - 1) {
                    let j = level - i;
                    net.close(tracer, i0.wrapping_add_signed(si * i as isize), j0.wrapping_add_signed(sj * j as isize), si, sj);
                }
            }
        }
    }
    net.lattice
}

fn lay_unidirectional(tracer: &Tracer, start: Node, fibre: Vec3, section: bool) -> Lattice {
    let mut first = tracer.trace(start, &fibre, -1.0, section);
    let before = first.len() - 1;
    first.reverse();
    first.pop();
    first.extend(tracer.trace(start, &fibre, 1.0, section));
    let count = first.len();
    // Lines at right angles to both sides
    let mut across: [Vec<Vec<Node>>; 2] = [Vec::with_capacity(count), Vec::with_capacity(count)];
    for (i, node) in first.iter().enumerate() {
        // Tangent of the first fibre, from the neighbours
        let t = if count == 1 { fibre } else { minus(&first[(i + 1).min(count - 1)].0, &first[i.saturating_sub(1)].0) };
        let c = cross(&node.1, &project(&t, &node.1));
        across[0].push(tracer.trace(*node, &c, 1.0, false));
        across[1].push(tracer.trace(*node, &c, -1.0, false));
    }
    let rows = [0, 1].map(|side: usize| across[side].iter().map(|line| line.len() - 1).max().unwrap_or(0));
    let mut net = Net::new(tracer.h, before, count - 1 - before, rows[1], rows[0]);
    let j0 = net.lattice.j0;
    for (i, node) in first.iter().enumerate() {
        net.put_if_free(i, j0, *node);
    }
    for k in 1..=rows[0].max(rows[1]) {
        for (side, sign) in [(0, 1isize), (1, -1)] {
            if k > rows[side] {
                continue;
            }
            let j = j0.wrapping_add_signed(sign * k as isize);
            let inner = j.wrapping_add_signed(-sign);
            for (i, line) in across[side].iter().enumerate() {
                if let Some(node) = line.get(k) {
                    if net.lattice.valid[net.lattice.index(i, inner)] {
                        net.put_if_free(i, j, *node);
                    }
                }
            }
            remove_folds(&mut net.lattice, j, inner, tracer.h);
        }
    }
    net.lattice
}

/// The lines across end where they meet: the fibre would get a kink there.
fn remove_folds(l: &mut Lattice, j: usize, inner: usize, h: f64) {
    let mut folded = vec![false; l.ni];
    for i in 0..l.ni - 1 {
        let (a, b) = (l.index(i, j), l.index(i + 1, j));
        if l.valid[a] && l.valid[b] {
            let old = minus(&l.nodes[l.index(i + 1, inner)], &l.nodes[l.index(i, inner)]);
            let stretched = dot(&minus(&l.nodes[b], &l.nodes[a]), &old);
            if !(stretched > MIN_STRETCH * h * norm(&old)) {
                folded[i] = true;
                folded[i + 1] = true;
            }
        }
    }
    for i in (0..l.ni).filter(|i| folded[*i]) {
        let q = l.index(i, j);
        l.valid[q] = false;
    }
}
