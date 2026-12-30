//! The sandwich panel as solid elements: one layer of elements per face, the
//! core between them in several layers.
//! Reference: eLamX2/Sandwich/kernel/src/model.rs

use crate::element::{element, gradient, plane_stress, strain, ElementMatrix, Mat6, Ply, GAUSS, NODES};
use crate::factor::{dot, Factor, HELD};
use crate::lanczos::buckling;
use crate::{Error, Progress, Stage};

/// More elements than this are refused: the finest plate has 9 600.
const MAX_ELEMENTS: usize = 40_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Free,
    /// Deflection and rotation about the edge normal held, as in the plate modules.
    Simple,
    /// Deflection and all rotations held, displacement in the plane free.
    Clamped,
}

/// Load per area on the upper or lower side, positive in z direction. It acts on
/// the elements whose centre lies in the rectangle.
#[derive(Clone, Debug)]
pub struct Pressure {
    pub top: bool,
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub value: f64,
}

pub struct Input {
    /// Mesh lines.
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Layers of elements from bottom to top, an even number.
    pub layers: Vec<Vec<Ply>>,
    /// Edges x = min, x = max, y = min, y = max.
    pub edges: [Edge; 4],
    pub pressures: Vec<Pressure>,
    /// n_x, n_y, n_xy.
    pub membrane: [f64; 3],
    /// Number of buckling modes.
    pub modes: usize,
    /// Strip for wrinkling: periodic in x, the same everywhere in y.
    pub strip: bool,
}

/// Displacements of the lower side, the middle and the upper side; u, v, w for
/// each point of the grid that has a point between any two mesh lines.
pub type Surfaces = Vec<f64>;

/// What the solution was made of, for whoever wants to check it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raw {
    /// x, y, z of each node; z = 0 in the middle of the core layers.
    pub nodes: Vec<f64>,
    /// The 20 nodes of each element: the corners below, the corners above, the
    /// middles of the edges below, above and upright.
    pub elements: Vec<u32>,
    /// u, v, w of each node under the loads across the plate.
    pub displacement: Vec<f64>,
    /// Loads on each node.
    pub load: Vec<f64>,
    /// Forces the supports put on each node: K u - f. Where an edge is kept
    /// straight they contain the forces that do that, which add up to a moment.
    pub reaction: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub unknowns: usize,
    /// Numbers in the factor of the stiffness matrix.
    pub factor_size: usize,
    /// |K u - f| / |f|.
    pub residual: f64,
    /// Uniform strain from the loads in the plane.
    pub strain: [f64; 3],
    pub displacement: Surfaces,
    /// Strains xx, yy, xy from bending: face (lower, upper), element x, y,
    /// Gauss point, bottom/middle/top.
    pub face_strain: Vec<f64>,
    /// Stresses zz, yz, xz: core layer, element x, y, Gauss point,
    /// bottom/middle/top.
    pub core_stress: Vec<f64>,
    pub eigenvalues: Vec<f64>,
    /// No buckling factor was found although there may be one, if a high one.
    pub buckling_unknown: bool,
    /// Buckling modes, largest displacement 1.
    pub modes: Vec<Surfaces>,
    /// Empty for a strip.
    pub raw: Raw,
}

struct Mesh {
    nx: usize,
    ny: usize,
    nz: usize,
    /// Node at each point of the grid of double fineness, -1 without one.
    id: Vec<i32>,
    nodes: Vec<[usize; 3]>,
    /// Equation of each degree of freedom or [`HELD`].
    equation: Vec<u32>,
    unknowns: usize,
}

impl Mesh {
    fn new(nx: usize, ny: usize, nz: usize) -> Mesh {
        let mut m = Mesh {
            nx,
            ny,
            nz,
            id: vec![-1; (2 * nx + 1) * (2 * ny + 1) * (2 * nz + 1)],
            nodes: Vec::new(),
            equation: Vec::new(),
            unknowns: 0,
        };
        m.dissect(0, nx, 0, ny);
        m
    }

    fn at(&self, i: usize, j: usize, k: usize) -> usize {
        (i * (2 * self.ny + 1) + j) * (2 * self.nz + 1) + k
    }

    fn node(&self, i: usize, j: usize, k: usize) -> usize {
        self.id[self.at(i, j, k)] as usize
    }

    fn add_column(&mut self, i: usize, j: usize) {
        for k in 0..=2 * self.nz {
            if i % 2 + j % 2 + k % 2 <= 1 {
                let a = self.at(i, j, k);
                self.id[a] = self.nodes.len() as i32;
                self.nodes.push([i, j, k]);
            }
        }
    }

    /// Nested dissection: number both halves first and the line between them
    /// last. That keeps the factor small.
    fn dissect(&mut self, x0: usize, x1: usize, y0: usize, y1: usize) {
        let (i0, i1) = (2 * x0 + usize::from(x0 > 0), 2 * x1 - usize::from(x1 < self.nx));
        let (j0, j1) = (2 * y0 + usize::from(y0 > 0), 2 * y1 - usize::from(y1 < self.ny));
        let (dx, dy) = (x1 - x0, y1 - y0);
        if dx <= 2 && dy <= 2 {
            for i in i0..=i1 {
                for j in j0..=j1 {
                    self.add_column(i, j);
                }
            }
        } else if dx >= dy {
            let m = (x0 + x1) / 2;
            self.dissect(x0, m, y0, y1);
            self.dissect(m, x1, y0, y1);
            for j in j0..=j1 {
                self.add_column(2 * m, j);
            }
        } else {
            let m = (y0 + y1) / 2;
            self.dissect(x0, x1, y0, m);
            self.dissect(x0, x1, m, y1);
            for i in i0..=i1 {
                self.add_column(i, 2 * m);
            }
        }
    }

    /// Supports and couplings; degrees of freedom that move together get the
    /// same equation.
    fn support(&mut self, input: &Input) {
        let (nx2, ny2, mid) = (2 * self.nx, 2 * self.ny, 2 * (self.nz / 2));
        let mut master: Vec<i32> = (0..3 * self.nodes.len() as i32).collect();
        if input.strip {
            for (q, &[i, _, k]) in self.nodes.iter().enumerate() {
                let m = self.node(if i == nx2 { 0 } else { i }, 0, k);
                for d in 0..3 {
                    master[3 * q + d] = (3 * m + d) as i32;
                }
            }
            let m = self.node(0, 0, mid);
            for d in 0..3 {
                master[3 * m + d] = -1;
            }
        } else {
            for (q, &[i, j, _]) in self.nodes.iter().enumerate() {
                let m = self.node(i, j, mid);
                for (edge, normal, there) in [
                    (input.edges[0], 0, i == 0),
                    (input.edges[1], 0, i == nx2),
                    (input.edges[2], 1, j == 0),
                    (input.edges[3], 1, j == ny2),
                ] {
                    if there && edge != Edge::Free {
                        master[3 * q + 2] = -1;
                        master[3 * q + 1 - normal] = (3 * m + 1 - normal) as i32;
                        if edge == Edge::Clamped {
                            master[3 * q + normal] = (3 * m + normal) as i32;
                        }
                    }
                }
            }
            // Rigid displacement and rotation in the plane; no loads act here
            let center = self.node(2 * (self.nx / 2), 2 * (self.ny / 2), mid);
            let side = self.node(0, 2 * (self.ny / 2), mid);
            for dof in [3 * center, 3 * center + 1, 3 * side + 1] {
                master[dof] = -1;
            }
            if input.edges.iter().all(|e| *e == Edge::Free) {
                // Forces in equilibrium: three points hold the plate without a force
                for (i, j) in [(0, 0), (nx2, 0), (0, ny2)] {
                    let q = self.node(i, j, mid);
                    master[3 * q + 2] = -1;
                }
            }
        }
        // The ends of a strip are one and the same and separate it once more:
        // last, like any other separator
        let (inner, ends): (Vec<usize>, Vec<usize>) =
            (0..self.nodes.len()).partition(|q| !input.strip || !(self.nodes[*q][0] == 0 || self.nodes[*q][0] == nx2));
        self.equation = vec![HELD; master.len()];
        let mut n = 0;
        for dof in inner.into_iter().chain(ends).flat_map(|q| 3 * q..3 * q + 3) {
            // A master may itself be held; the chain goes no further than that
            let m = if master[dof] < 0 { -1 } else { master[master[dof] as usize] };
            if m < 0 {
                continue;
            }
            if self.equation[m as usize] == HELD {
                self.equation[m as usize] = n;
                n += 1;
            }
            self.equation[dof] = self.equation[m as usize];
        }
        self.unknowns = n as usize;
    }

    fn element_nodes(&self, e: [usize; 3]) -> [usize; 20] {
        NODES.map(|n| {
            let p = |d: usize| (2 * e[d] as i64 + 1 + i64::from(n[d])) as usize;
            self.node(p(0), p(1), p(2))
        })
    }

    /// Displacements on the whole grid; the middle of an element has no node,
    /// there the shape functions apply.
    fn surfaces(&self, u: &[f64]) -> Surfaces {
        let (ni, nj) = (2 * self.nx + 1, 2 * self.ny + 1);
        let mut s = vec![0.0; 9 * ni * nj];
        for (level, k) in [0, 2 * (self.nz / 2), 2 * self.nz].into_iter().enumerate() {
            let value = |i: usize, j: usize, d: usize| u[3 * self.node(i, j, k) + d];
            for i in 0..ni {
                for j in 0..nj {
                    for d in 0..3 {
                        s[((level * ni + i) * nj + j) * 3 + d] = if i % 2 == 1 && j % 2 == 1 {
                            let corners = value(i - 1, j - 1, d) + value(i + 1, j - 1, d) + value(i - 1, j + 1, d) + value(i + 1, j + 1, d);
                            let sides = value(i - 1, j, d) + value(i + 1, j, d) + value(i, j - 1, d) + value(i, j + 1, d);
                            0.5 * sides - 0.25 * corners
                        } else {
                            value(i, j, d)
                        };
                    }
                }
            }
        }
        s
    }

    /// Displacement of every degree of freedom from the solution of the equations.
    fn expand(&self, x: &[f64]) -> Vec<f64> {
        self.equation.iter().map(|&eq| if eq == HELD { 0.0 } else { x[eq as usize] }).collect()
    }

    /// The reverse for forces: the sum over all that share an equation.
    fn gather(&self, f: &[f64]) -> Vec<f64> {
        let mut x = vec![0.0; self.unknowns];
        for (eq, f) in self.equation.iter().zip(f).filter(|(eq, _)| **eq != HELD) {
            x[*eq as usize] += f;
        }
        x
    }
}

/// Classes of equal mesh widths: elements of the same size have the same matrix.
fn classes(lines: &[f64]) -> (Vec<f64>, Vec<usize>) {
    let mut sizes: Vec<f64> = Vec::new();
    let index = lines
        .windows(2)
        .map(|p| {
            let h = p[1] - p[0];
            sizes.iter().position(|s| (s / h - 1.0).abs() < 1e-9).unwrap_or_else(|| {
                sizes.push(h);
                sizes.len() - 1
            })
        })
        .collect();
    (sizes, index)
}

struct Model<'a> {
    input: &'a Input,
    mesh: Mesh,
    /// Nodes of each element.
    nodes: Vec<[usize; 20]>,
    matrices: Vec<ElementMatrix>,
    /// Matrix of each element.
    matrix: Vec<u32>,
}

impl Model<'_> {
    fn new(input: &Input) -> Model<'_> {
        let mut mesh = Mesh::new(input.x.len() - 1, input.y.len() - 1, input.layers.len());
        mesh.support(input);
        let (hx, class_x) = classes(&input.x);
        let (hy, class_y) = classes(&input.y);
        let mut matrices = Vec::new();
        for x in &hx {
            for y in &hy {
                matrices.extend(input.layers.iter().map(|plies| element(*x, *y, plies)));
            }
        }
        let mut nodes = Vec::new();
        let mut matrix = Vec::new();
        for (i, x) in class_x.iter().enumerate() {
            for (j, y) in class_y.iter().enumerate() {
                for k in 0..mesh.nz {
                    nodes.push(mesh.element_nodes([i, j, k]));
                    matrix.push(((x * hy.len() + y) * mesh.nz + k) as u32);
                }
            }
        }
        Model { input, mesh, nodes, matrices, matrix }
    }

    fn element(&self, i: usize, j: usize, layer: usize) -> usize {
        (i * self.mesh.ny + j) * self.mesh.nz + layer
    }

    fn factor(&self, progress: &mut dyn FnMut(f64) -> bool) -> Result<Factor, Error> {
        let unknowns: Vec<Vec<u32>> = self
            .nodes
            .iter()
            .map(|nodes| nodes.iter().flat_map(|q| &self.mesh.equation[3 * q..3 * q + 3]).copied().collect())
            .collect();
        // The unknowns by where they are: equal parts of the plate see the ones
        // around them in the same order
        let mut nodes: Vec<usize> = (0..self.mesh.nodes.len()).collect();
        nodes.sort_unstable_by_key(|q| self.mesh.nodes[*q]);
        let mut rank = vec![0; self.mesh.unknowns];
        for (r, dof) in nodes.into_iter().flat_map(|q| 3 * q..3 * q + 3).enumerate() {
            if self.mesh.equation[dof] != HELD {
                rank[self.mesh.equation[dof] as usize] = r as u32;
            }
        }
        Factor::new(self.mesh.unknowns, &unknowns, &self.matrix, |m| &self.matrices[m as usize].k, &rank, progress)
    }

    /// Forces on all nodes that belong to these displacements.
    fn forces(&self, u: &[f64]) -> Vec<f64> {
        let mut f = vec![0.0; u.len()];
        for (nodes, m) in self.nodes.iter().zip(&self.matrix) {
            let local = local(nodes, u);
            for (a, q) in nodes.iter().enumerate() {
                for d in 0..3 {
                    f[3 * q + d] += dot(&self.matrices[*m as usize].k[(3 * a + d) * 60..][..60], &local);
                }
            }
        }
        f
    }

    /// Product of the negative geometric stiffness with a vector. Only with the
    /// deflection, as in plate theory: otherwise the plate, held in its plane at
    /// single points only, buckles by turning about the z axis.
    fn geometric(&self, x: &[f64]) -> Vec<f64> {
        let mut y = vec![0.0; x.len()];
        for (nodes, m) in self.nodes.iter().zip(&self.matrix) {
            let equations = nodes.map(|q| self.mesh.equation[3 * q + 2]);
            let w = equations.map(|eq| if eq == HELD { 0.0 } else { x[eq as usize] });
            for (a, eq) in equations.iter().enumerate().filter(|(_, eq)| **eq != HELD) {
                y[*eq as usize] -= dot(&self.matrices[*m as usize].g[a * 20..][..20], &w);
            }
        }
        y
    }

    /// Loads on all nodes, held ones included.
    fn load(&self) -> Vec<f64> {
        let mesh = &self.mesh;
        let (x, y) = (&self.input.x, &self.input.y);
        let mut f = vec![0.0; mesh.equation.len()];
        for load in &self.input.pressures {
            let layer = if load.top { mesh.nz - 1 } else { 0 };
            let side = if load.top { 1 } else { -1 };
            for i in 0..mesh.nx {
                for j in 0..mesh.ny {
                    let (cx, cy) = ((x[i] + x[i + 1]) / 2.0, (y[j] + y[j + 1]) / 2.0);
                    if cx < load.x[0] || cx > load.x[1] || cy < load.y[0] || cy > load.y[1] {
                        continue;
                    }
                    let force = load.value * (x[i + 1] - x[i]) * (y[j + 1] - y[j]);
                    let nodes = &self.nodes[self.element(i, j, layer)];
                    for (n, q) in NODES.iter().zip(nodes).filter(|(n, _)| n[2] == side) {
                        f[3 * q + 2] += force * if n[0] != 0 && n[1] != 0 { -1.0 / 12.0 } else { 1.0 / 3.0 };
                    }
                }
            }
        }
        f
    }

    /// All six strains at the Gauss points of a layer of elements, at its
    /// bottom, middle and top.
    fn strains(&self, layer: usize, u: &[f64]) -> Vec<[f64; 6]> {
        let (x, y) = (&self.input.x, &self.input.y);
        let hz: f64 = self.input.layers[layer].iter().map(|p| p.t).sum();
        let mut points = Vec::with_capacity(12 * self.mesh.nx * self.mesh.ny);
        for i in 0..self.mesh.nx {
            for j in 0..self.mesh.ny {
                let h = [x[i + 1] - x[i], y[j + 1] - y[j], hz];
                let local = local(&self.nodes[self.element(i, j, layer)], u);
                for gx in [-GAUSS, GAUSS] {
                    for gy in [-GAUSS, GAUSS] {
                        for gz in [-1.0, 0.0, 1.0] {
                            points.push(strain(&gradient([gx, gy, gz], h), &local));
                        }
                    }
                }
            }
        }
        points
    }

    fn results(&self, u: Vec<f64>, load: Vec<f64>, reaction: Vec<f64>, out: &mut Output) {
        let mesh = &self.mesh;
        out.displacement = mesh.surfaces(&u);
        for layer in [0, mesh.nz - 1] {
            out.face_strain.extend(self.strains(layer, &u).iter().flat_map(|e| [e[0], e[1], e[5]]));
        }
        for layer in 1..mesh.nz - 1 {
            let c: &Mat6 = &self.input.layers[layer][0].c;
            let stress = |e: &[f64; 6]| [2, 3, 4].map(|i| (0..6).map(|j| c[i][j] * e[j]).sum::<f64>());
            out.core_stress.extend(self.strains(layer, &u).iter().flat_map(stress));
        }
        // Heights of the grid, zero in the middle of the core
        let mut z = vec![0.0];
        for layer in &self.input.layers {
            let bottom = z[z.len() - 1];
            let t: f64 = layer.iter().map(|p| p.t).sum();
            z.extend([bottom + t / 2.0, bottom + t]);
        }
        let middle = z[2 * (mesh.nz / 2)];
        let line = |lines: &[f64], i: usize| (lines[i / 2] + lines[i.div_ceil(2)]) / 2.0;
        out.raw = Raw {
            nodes: mesh.nodes.iter().flat_map(|&[i, j, k]| [line(&self.input.x, i), line(&self.input.y, j), z[k] - middle]).collect(),
            elements: self.nodes.iter().flatten().map(|q| *q as u32).collect(),
            displacement: u,
            load,
            reaction,
        };
    }
}

fn local(nodes: &[usize; 20], u: &[f64]) -> [f64; 60] {
    let mut l = [0.0; 60];
    for (l, q) in l.as_chunks_mut::<3>().0.iter_mut().zip(nodes) {
        l.copy_from_slice(&u[3 * q..3 * q + 3]);
    }
    l
}

/// Uniform strain of the plate under loads in its plane, which act at the elastic
/// centre. The edge stays straight, and the prestress of each ply follows.
fn membrane(layers: &mut [Vec<Ply>], n: [f64; 3]) -> Result<[f64; 3], Error> {
    let mut a = [[0.0; 3]; 3];
    for ply in layers.iter().flatten() {
        let q = plane_stress(&ply.c);
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += q[i][j] * ply.t;
            }
        }
    }
    let minor = |i: usize, j: usize| {
        let (r, s) = ((i + 1) % 3, (i + 2) % 3);
        let (t, u) = ((j + 1) % 3, (j + 2) % 3);
        a[r][t] * a[s][u] - a[r][u] * a[s][t]
    };
    let det: f64 = (0..3).map(|j| a[0][j] * minor(0, j)).sum();
    if !(det > 0.0) || !det.is_finite() {
        return Err(Error::Input);
    }
    let eps = [0, 1, 2].map(|i| (0..3).map(|j| minor(j, i) * n[j]).sum::<f64>() / det);
    for ply in layers.iter_mut().flatten() {
        let q = plane_stress(&ply.c);
        ply.prestress = [0, 1, 2].map(|i| (0..3).map(|j| q[i][j] * eps[j]).sum());
    }
    Ok(eps)
}

fn check(input: &Input) -> Result<(), Error> {
    let lines = |l: &[f64]| l.len() >= 2 && l.iter().all(|v| v.is_finite()) && l.windows(2).all(|p| p[1] > p[0]);
    let nz = input.layers.len();
    if !lines(&input.x) || !lines(&input.y) || nz < 4 || !nz.is_multiple_of(2) {
        return Err(Error::Input);
    }
    if input.layers.iter().any(|l| l.is_empty() || l.iter().any(|p| !(p.t > 0.0 && p.t.is_finite()))) {
        return Err(Error::Input);
    }
    if input.membrane.iter().chain(input.pressures.iter().map(|p| &p.value)).any(|v| !v.is_finite()) {
        return Err(Error::Input);
    }
    if (input.x.len() - 1).saturating_mul(input.y.len() - 1).saturating_mul(nz) > MAX_ELEMENTS {
        return Err(Error::Memory);
    }
    let supported = input.edges.iter().filter(|e| **e != Edge::Free).count();
    if !input.strip && supported == 1 && !input.edges.contains(&Edge::Clamped) {
        // The plate folds down about its only, simply supported edge
        return Err(Error::Singular);
    }
    Ok(())
}

/// Solves the model for the loads and, if there are loads in the plane and modes
/// are asked for, for buckling.
pub fn solve(mut input: Input, progress: &mut Progress) -> Result<Output, Error> {
    check(&input)?;
    let mut out = Output { strain: membrane(&mut input.layers, input.membrane)?, ..Output::default() };
    let model = Model::new(&input);
    out.unknowns = model.mesh.unknowns;
    let factor = model.factor(&mut |part| progress(Stage::Factor, part))?;
    out.factor_size = factor.size();
    if !input.strip {
        let load = model.load();
        let f = model.mesh.gather(&load);
        let u = model.mesh.expand(&factor.solve(&f));
        let mut reaction = model.forces(&u);
        for (r, f) in reaction.iter_mut().zip(&load) {
            *r -= f;
        }
        let size = dot(&f, &f);
        if size > 0.0 {
            let rest = model.mesh.gather(&reaction);
            out.residual = (dot(&rest, &rest) / size).sqrt();
            if !(out.residual < 1e-5) {
                return Err(Error::Singular);
            }
        }
        model.results(u, load, reaction, &mut out);
    }
    if input.modes > 0 && input.membrane.iter().any(|v| *v != 0.0) {
        let geometric = |x: &[f64]| model.geometric(x);
        let found = match buckling(model.mesh.unknowns, &factor, input.modes, geometric, &mut |part| progress(Stage::Buckling, part)) {
            // The rest of the results is as good as without buckling
            Err(Error::NotConverged) if !input.strip => {
                out.buckling_unknown = true;
                Vec::new()
            }
            found => found?,
        };
        for (value, x) in found {
            let mut mode = model.mesh.surfaces(&model.mesh.expand(&x));
            let largest = mode.iter().fold(0f64, |m, v| if v.abs() > m.abs() { *v } else { m });
            if !value.is_finite() || largest == 0.0 || !largest.is_finite() {
                return Err(Error::NotConverged);
            }
            mode.iter_mut().for_each(|v| *v /= largest);
            out.eigenvalues.push(value);
            out.modes.push(mode);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::{rotate, Material};
    use std::f64::consts::PI;

    const A: f64 = 500.0;
    const B: f64 = 300.0;
    const EF: f64 = 70000.0;
    const TC: f64 = 20.0;

    fn iso(e: f64) -> Mat6 {
        let g = e / 2.6;
        Material { e: [e; 3], nu: [0.3; 3], g: [g; 3] }.stiffness().unwrap()
    }

    fn lines(l: f64, n: usize) -> Vec<f64> {
        (0..=n).map(|i| l * i as f64 / n as f64).collect()
    }

    fn sandwich(face: Vec<Ply>, core: f64, tc: f64, n: usize) -> Vec<Vec<Ply>> {
        let mut top = face.clone();
        top.reverse();
        let mut l = vec![face];
        l.extend((0..n).map(|_| vec![Ply { t: tc / n as f64, c: iso(core), prestress: [0.0; 3] }]));
        l.push(top);
        l
    }

    fn face(t: f64) -> Vec<Ply> {
        vec![Ply { t, c: iso(EF), prestress: [0.0; 3] }]
    }

    fn plate(layers: Vec<Vec<Ply>>, nx: usize, ny: usize) -> Input {
        Input { x: lines(A, nx), y: lines(B, ny), layers, edges: [Edge::Simple; 4], pressures: vec![], membrane: [0.0; 3], modes: 0, strip: false }
    }

    fn pressure(value: f64) -> Vec<Pressure> {
        vec![Pressure { top: true, x: [-1e9, 1e9], y: [-1e9, 1e9], value }]
    }

    fn run(input: Input) -> Output {
        solve(input, &mut |_, _| true).unwrap()
    }

    fn deflection(out: &Output, nx: usize, ny: usize, level: usize) -> f64 {
        let (ni, nj) = (2 * nx + 1, 2 * ny + 1);
        out.displacement[((level * ni + nx) * nj + ny) * 3 + 2]
    }

    /// Bending stiffness without and with that of the faces themselves, shear
    /// stiffness (equal faces)
    fn stiffness(tf: f64, core: f64, tc: f64) -> (f64, f64, f64) {
        let (d, m) = (tc + tf, 1.0 - 0.09);
        (EF * tf * d * d / 2.0 / m + core * tc.powi(3) / 12.0 / m, EF * tf.powi(3) / 6.0 / m, core / 2.6 * d * d / tc)
    }

    /// Plate with shear deformation after Navier
    fn navier(tf: f64, core: f64, tc: f64, p: f64) -> (f64, f64) {
        let (d, df, s) = stiffness(tf, core, tc);
        let (mut w, mut n) = (0.0, f64::MAX);
        for i in 1..200 {
            for j in 1..200 {
                let (fi, fj) = (f64::from(i), f64::from(j));
                let l = PI * PI * (fi * fi / A / A + fj * fj / B / B);
                let k = 1.0 / (1.0 / (d * l * l) + 1.0 / (s * l)) + df * l * l;
                if i % 2 == 1 && j % 2 == 1 {
                    w += 16.0 * p / (PI * PI * fi * fj) / k * (fi * PI / 2.0).sin() * (fj * PI / 2.0).sin();
                }
                n = n.min(k / (fi * PI / A).powi(2));
            }
        }
        (w, n)
    }

    #[test]
    fn simply_supported_plate() {
        for core in [100.0, 1000.0] {
            let mut input = plate(sandwich(face(1.0), core, TC, 2), 20, 12);
            input.pressures = pressure(0.01);
            input.membrane = [-1.0, 0.0, 0.0];
            input.modes = 2;
            let out = run(input);
            let (w, n) = navier(1.0, core, TC, 0.01);
            assert!((deflection(&out, 20, 12, 1) / w - 1.0).abs() < 0.01, "{} {w}", deflection(&out, 20, 12, 1));
            assert!((out.eigenvalues[0] / n - 1.0).abs() < 0.03, "{} {n}", out.eigenvalues[0]);
            assert!(out.eigenvalues[1] >= out.eigenvalues[0]);
            assert!(out.modes[0].iter().all(|v| v.abs() <= 1.0 + 1e-12));
        }
    }

    #[test]
    fn finer_mesh_changes_little() {
        let mut values = Vec::new();
        for (nx, ny, nz) in [(16, 10, 2), (30, 20, 4)] {
            let mut input = plate(sandwich(face(1.0), 100.0, TC, nz), nx, ny);
            input.edges = [Edge::Clamped; 4];
            input.pressures = pressure(0.01);
            let out = run(input);
            values.push(deflection(&out, nx, ny, 1));
        }
        assert!((values[0] / values[1] - 1.0).abs() < 0.01, "{values:?}");
    }

    /// A patch of pressure above or below: same load, same direction
    #[test]
    fn pressure_on_both_sides() {
        let mut values = Vec::new();
        for top in [true, false] {
            let mut input = plate(sandwich(face(1.0), 100.0, TC, 2), 10, 6);
            input.pressures = vec![Pressure { top, x: [100.0, 300.0], y: [0.0, B], value: -0.01 }];
            values.push(deflection(&run(input), 10, 6, 1));
        }
        assert!(values[0] < 0.0 && (values[0] / values[1] - 1.0).abs() < 1e-3, "{values:?}");
    }

    /// A beam free on all sides under forces in equilibrium, against beam theory
    /// with shear
    #[test]
    fn three_point_bending() {
        let (l, b, c) = (400.0f64, 60.0, 4.0);
        let force = 100.0;
        let mut x = vec![0.0, 18.0, 22.0];
        x.extend((1..12).map(|i| 22.0 + 196.0 * f64::from(i) / 12.0));
        x.extend([218.0, 222.0]);
        x.extend((1..12).map(|i| 222.0 + 196.0 * f64::from(i) / 12.0));
        x.extend([418.0, 422.0, 440.0]);
        let strip = |center: f64, top: bool, f: f64| Pressure { top, x: [center - c / 2.0, center + c / 2.0], y: [0.0, b], value: f / (b * c) };
        let mut input = plate(sandwich(face(1.0), 100.0, TC, 4), 1, 1);
        input.x = x.clone();
        input.y = lines(b, 4);
        input.edges = [Edge::Free; 4];
        input.pressures = vec![strip(220.0, true, -force), strip(20.0, false, force / 2.0), strip(420.0, false, force / 2.0)];
        let out = run(input);
        let nj = 9;
        // Middle surface, so that the local indentation does not count
        let w = |at: f64| {
            let e = (0..x.len() - 1).find(|e| ((x[*e] + x[e + 1]) / 2.0 - at).abs() < 1e-9).unwrap();
            out.displacement[(((2 * x.len() - 1) + 2 * e + 1) * nj + nj / 2) * 3 + 2]
        };
        let bend = w(220.0) - (w(20.0) + w(420.0)) / 2.0;
        let d = EF * (21.0f64.powi(2) / 2.0 + 1.0 / 6.0) + 100.0 * TC.powi(3) / 12.0;
        let s = 100.0 / 2.6 * 21.0 * 21.0 / TC;
        let theory = -(force / b) * (l.powi(3) / 48.0 / d + l / 4.0 / s);
        assert!((bend / theory - 1.0).abs() < 0.04, "{bend} {theory}");
        // Core shear halfway between load and support: Q / d
        let ny = 4;
        let e = 2 + 6;
        let q = ((x.len() - 1 + e) * ny + 2) * 4 * 3 * 3 + 3 + 2;
        assert!((out.core_stress[q].abs() / (force / 2.0 / b / 21.0) - 1.0).abs() < 0.03, "{}", out.core_stress[q]);
    }

    /// Angles in the faces: a plate with a very stiff core against classical
    /// laminate theory (cross-ply, Navier)
    #[test]
    fn layered_faces_match_laminate_theory() {
        let m = Material { e: [140000.0, 9000.0, 9000.0], nu: [0.3, 0.3, 0.4], g: [5000.0, 5000.0, 3200.0] }.stiffness().unwrap();
        let ply = |t: f64, a: f64| Ply { t, c: rotate(&m, a), prestress: [0.0; 3] };
        // Laminate (90/0/core/0/90), all of one material, thin against its length
        let bottom = vec![ply(0.25, 90.0), ply(0.5, 0.0)];
        let mut top = bottom.clone();
        top.reverse();
        let mut layers = vec![bottom];
        layers.extend([vec![ply(0.5, 90.0)], vec![ply(0.5, 90.0)]]);
        layers.push(top);
        let (mut dm, mut z) = ([[0.0; 3]; 3], -1.25);
        for p in layers.iter().flatten() {
            let q = plane_stress(&p.c);
            for i in 0..3 {
                for j in 0..3 {
                    dm[i][j] += q[i][j] * ((z + p.t).powi(3) - f64::powi(z, 3)) / 3.0;
                }
            }
            z += p.t;
        }
        let mut input = plate(layers, 20, 12);
        input.pressures = pressure(0.001);
        let out = run(input);
        let mut w = 0.0;
        for i in (1..100).step_by(2) {
            for j in (1..100).step_by(2) {
                let (x, y) = (f64::from(i) * PI / A, f64::from(j) * PI / B);
                let k = dm[0][0] * x.powi(4) + 2.0 * (dm[0][1] + 2.0 * dm[2][2]) * x * x * y * y + dm[1][1] * y.powi(4);
                w += 0.016 / (PI * PI * f64::from(i * j)) / k * (f64::from(i) * PI / 2.0).sin() * (f64::from(j) * PI / 2.0).sin();
            }
        }
        assert!((deflection(&out, 20, 12, 1) / w - 1.0).abs() < 0.01, "{} {w}", deflection(&out, 20, 12, 1));
    }

    /// The strip against the solution for a face on a thick isotropic core
    #[test]
    fn wrinkling_of_a_strip() {
        let (tf, ec, tc) = (0.5, 50.0, 60.0);
        let df = EF * f64::powi(tf, 3) / 12.0 / 0.91;
        // Half space in plane strain whose edge the face holds in x: foundation c * k
        let c = 4.0 * (ec / 2.6) * 0.7 / (3.0 - 4.0 * 0.3);
        let k = (c / 2.0 / df).cbrt();
        // Both faces and the share of the load the core takes
        let expected = 2.0 * 3.0 * df * k * k * (1.0 + ec * tc / (2.0 * EF * tf));
        let mut core = Vec::new();
        for t in [2.0, 4.0, 8.0, 16.0, 16.0, 8.0, 4.0, 2.0] {
            core.push(vec![Ply { t: t * tc / 60.0, c: iso(ec), prestress: [0.0; 3] }]);
        }
        let mut layers = vec![face(tf)];
        layers.append(&mut core);
        layers.push(face(tf));
        let length = 6.0 * 2.0 * PI / k;
        let out = run(Input { x: lines(length, 60), y: vec![0.0, length / 60.0], layers, edges: [Edge::Free; 4], pressures: vec![], membrane: [-1.0, 0.0, 0.0], modes: 1, strip: true });
        assert!((out.eigenvalues[0] / expected - 1.0).abs() < 0.03, "{} {expected}", out.eigenvalues[0]);
    }

    #[test]
    fn unsupported_plates_are_refused() {
        let mut input = plate(sandwich(face(1.0), 100.0, TC, 2), 4, 4);
        input.edges = [Edge::Simple, Edge::Free, Edge::Free, Edge::Free];
        assert!(matches!(solve(input, &mut |_, _| true), Err(Error::Singular)));
        let input = plate(sandwich(face(1.0), 100.0, TC, 3), 4, 4);
        assert!(matches!(solve(input, &mut |_, _| true), Err(Error::Input)));
        let input = plate(sandwich(face(1.0), 100.0, TC, 2), 4, 4);
        assert!(matches!(solve(input, &mut |_, _| false), Err(Error::Cancelled)));
    }

    /// Loads in the plane: the plies are in equilibrium with them
    #[test]
    fn membrane_strain() {
        let mut layers = sandwich(face(1.0), 100.0, TC, 2);
        let n = [-10.0, 4.0, 3.0];
        let eps = membrane(&mut layers, n).unwrap();
        for i in 0..3 {
            let sum: f64 = layers.iter().flatten().map(|p| p.prestress[i] * p.t).sum();
            assert!((sum - n[i]).abs() < 1e-9);
        }
        assert!(eps[0] < 0.0 && eps[1] > 0.0);
    }

    /// The supports carry the load, and the forces in the free nodes cancel out.
    #[test]
    fn reactions_balance_the_load() {
        let mut input = plate(sandwich(face(1.0), 100.0, TC, 2), 10, 6);
        input.edges = [Edge::Clamped, Edge::Simple, Edge::Free, Edge::Simple];
        input.pressures = pressure(0.01);
        let raw = run(input).raw;
        let sum = |f: &[f64], d: usize| f.as_chunks::<3>().0.iter().map(|p| p[d]).sum::<f64>();
        assert!((sum(&raw.load, 2) - 0.01 * A * B).abs() < 1e-9);
        for d in 0..3 {
            assert!((sum(&raw.reaction, d) + sum(&raw.load, d)).abs() < 1e-6 * 0.01 * A * B, "{d}");
        }
        // Moments about the centre
        for d in 0..2 {
            let moment: f64 = raw.nodes.as_chunks::<3>().0.iter().zip(raw.load.as_chunks::<3>().0.iter().zip(raw.reaction.as_chunks::<3>().0.iter())).map(|(x, (f, r))| x[d] * (f[2] + r[2]) - x[2] * (f[d] + r[d])).sum();
            assert!(moment.abs() < 1e-6 * 0.01 * A * B * A, "{d}: {moment}");
        }
        for (x, r) in raw.nodes.as_chunks::<3>().0.iter().zip(raw.reaction.as_chunks::<3>().0.iter()) {
            let free = x[0].abs() < A && x[0] > 1.0 && x[0] < A - 1.0 && x[1] > -1.0 && x[1] < B - 1.0;
            assert!(!free || r.iter().all(|v| v.abs() < 1e-5), "{x:?} {r:?}");
        }
        assert_eq!(raw.elements.len(), 20 * 10 * 6 * 4);
    }

    #[test]
    fn excessive_meshes_are_refused_before_anything_is_calculated() {
        let input = plate(sandwich(face(1.0), 100.0, TC, 2), 2000, 40);
        assert!(matches!(solve(input, &mut |_, _| panic!("calculates")), Err(Error::Memory)));
    }
}
