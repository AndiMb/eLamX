//! Tensile stress across the plies in the corner of an angle that a moment
//! opens.
//!
//! The corner is a curved beam under a pure moment, calculated with its single
//! plies. Unknown are S(r) = r sigma_r, from which equilibrium gives
//! sigma_theta = S', the rotation and the strains along the width, which are
//! linear over the thickness; they make the complementary energy stationary.
//! The closed solution for one smeared material (Lekhnitskii; NASA TM, appendix
//! A, https://ntrs.nasa.gov/citations/19920020150; basis of ASTM D6415) is in
//! the raw data only: for laminates with blocks of equal plies it is up to 60 %
//! on the unsafe side.
//!
//! Reference: `CornerUnfolding.java`.

use super::interlaminar::{material, strength};
use super::{DetailError, DetailNote, MaterialProperty};
use crate::clt::{CltLaminate, CltLayer};
use crate::model::{Material, R33T};
use crate::spring_in::SpringInInput;
use serde::Serialize;
use std::collections::HashMap;

/// Elements with quadratic shape functions per ply.
const ELEMENTS: usize = 40;
/// Which points of the curve are in the result: 10 sections per ply.
const STEP: usize = 8;
const GLOBAL: usize = 5;
/// Direction of the stress for strain and curvature along the width, shear and
/// twist; the rotation follows.
const COMPONENT: [usize; 4] = [1, 1, 2, 2];
const ROTATION: usize = 4;
const TOLERANCE: f64 = 1.0e-6;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct CornerResult {
    pub inner_radius: f64,
    pub outer_radius: f64,
    /// From the inside to the outside, in mm.
    pub radii: Vec<f64>,
    /// Radial stress there in MPa, tension positive.
    pub stresses: Vec<f64>,
    /// The largest tensile stress in MPa; 0 if nothing pulls the plies apart.
    pub maximum: f64,
    /// Its radius, `None` if there is none.
    pub radius: Option<f64>,
    /// Number of the ply with the smallest reserve factor, without strengths of
    /// the one with the largest stress; `None` if nothing pulls.
    pub layer_number: Option<usize>,
    /// `None` without tension or strengths.
    pub reserve_factor: Option<f64>,
    pub notes: Vec<DetailNote>,
}

/// The radius of `input` is that of the mid-plane; ply 1 lies outside.
pub fn calculate(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    input: &SpringInInput,
) -> Result<CornerResult, DetailError> {
    super::check_laminate(laminate)?;
    let moment = super::allowed("opening_moment", input.opening_moment, true)?;
    super::allowed("radius", input.radius, true)?;
    let thickness = laminate.tges();
    let inner = input.radius - 0.5 * thickness;
    if !(inner > 0.0) {
        return Err(DetailError::InnerRadius { smallest: 0.5 * thickness });
    }
    // From the inside to the outside, with Young's modulus across the ply.
    let mut plies = Vec::with_capacity(laminate.layers().len());
    for layer in laminate.layers().iter().rev() {
        let material = material(materials, layer.material_id())?;
        if !(material.e_nor > 0.0) {
            let property = MaterialProperty { property: "e_nor".into(), material: material.name.clone() };
            return Err(DetailError::MissingProperty { property });
        }
        plies.push((layer, material));
    }
    let beam = Beam::new(&plies, hoop(input), inner, moment)?;

    let mut maximum = 0.0;
    let mut radius = None;
    let mut layer_of_maximum = None;
    let mut reserve_factor = f64::INFINITY;
    let mut layer_of_reserve = None;
    let mut missing = Vec::new();
    for (i, (layer, material)) in plies.iter().enumerate() {
        let (r, stress) = beam.peak(i);
        let pulls = stress > TOLERANCE * beam.scale;
        if pulls && stress > maximum {
            maximum = stress;
            radius = Some(r);
            layer_of_maximum = Some(layer.number);
        }
        match strength(material, R33T) {
            None => {
                let property = MaterialProperty { property: "r33t".into(), material: material.name.clone() };
                if !missing.contains(&property) {
                    missing.push(property);
                }
            }
            Some(strength) if pulls && strength / stress < reserve_factor => {
                reserve_factor = strength / stress;
                layer_of_reserve = Some(layer.number);
            }
            Some(_) => {}
        }
    }

    let known = maximum > 0.0 && missing.is_empty();
    let mut notes = Vec::new();
    if maximum == 0.0 {
        notes.push(if moment == 0.0 { DetailNote::CornerUnloaded } else { DetailNote::CornerClosing });
    } else if !known {
        notes.push(DetailNote::MissingInterlaminarStrength { properties: missing });
    }
    if inner < thickness {
        notes.push(DetailNote::TightCorner);
    }
    if !laminate.is_symmetric() {
        notes.push(DetailNote::FirstPlyOutside);
    }
    notes.push(DetailNote::CornerScope);
    Ok(CornerResult {
        inner_radius: inner,
        outer_radius: inner + thickness,
        radii: beam.radii.iter().copied().step_by(STEP).collect(),
        stresses: beam.stresses.iter().copied().step_by(STEP).collect(),
        maximum,
        radius,
        layer_number: if known { layer_of_reserve } else { layer_of_maximum },
        reserve_factor: known.then_some(reserve_factor),
        notes,
    })
}

/// Which global direction runs around the corner.
pub(super) fn hoop(input: &SpringInInput) -> usize {
    if input.zero_deg_as_circum_dir {
        0
    } else {
        1
    }
}

/// One smeared material with the closed solution, for the raw data.
#[derive(Debug, Clone, Copy)]
pub(super) struct Smeared {
    pub e_theta: f64,
    pub e_r: f64,
    pub kappa: f64,
    pub g: f64,
    inner: f64,
    outer: f64,
    moment: f64,
}

impl Smeared {
    pub fn new(laminate: &CltLaminate, materials: &HashMap<String, Material>, input: &SpringInInput) -> Self {
        let t = laminate.tges();
        let hoop = hoop(input);
        let e_theta = 12.0 / (t * t * t * laminate.d_inv_block()[hoop][hoop]);
        let moduli = laminate.layers().iter().filter_map(|l| materials.get(l.material_id())).map(|m| m.e_nor);
        Self::of(e_theta, moduli.fold(f64::INFINITY, f64::min), input.radius - 0.5 * t, t, input.opening_moment)
    }

    pub fn of(e_theta: f64, e_r: f64, inner: f64, thickness: f64, moment: f64) -> Self {
        let mut kappa = (e_theta / e_r).sqrt();
        if (kappa - 1.0).abs() < 1.0e-4 {
            kappa = 1.0001; // a removable singularity
        }
        let outer = inner + thickness;
        let rho = inner / outer;
        let upper = 1.0 - rho.powf(2.0 * kappa);
        let plus = 1.0 - rho.powf(kappa + 1.0);
        let minus = 1.0 - rho.powf(kappa - 1.0);
        let g = 0.5 * (1.0 - rho * rho) - kappa / (kappa + 1.0) * plus * plus / upper
            + kappa * rho * rho / (kappa - 1.0) * minus * minus / upper;
        Smeared { e_theta, e_r, kappa, g, inner, outer, moment }
    }

    pub fn stress(&self, radius: f64) -> f64 {
        let Smeared { kappa, g, inner, outer, moment, .. } = *self;
        let rho = inner / outer;
        let upper = 1.0 - rho.powf(2.0 * kappa);
        -moment / (outer * outer * g)
            * (1.0 - (1.0 - rho.powf(kappa + 1.0)) / upper * (radius / outer).powf(kappa - 1.0)
                - (1.0 - rho.powf(kappa - 1.0)) / upper * rho.powf(kappa + 1.0) * (outer / radius).powf(kappa + 1.0))
    }

    /// The largest magnitude of the radial stress; there is exactly one between
    /// the edges.
    pub fn peak(&self) -> f64 {
        let (mut a, mut b) = (self.inner, self.outer);
        for _ in 0..100 {
            let (left, right) = (a + (b - a) / 3.0, b - (b - a) / 3.0);
            if self.stress(left).abs() < self.stress(right).abs() {
                a = left;
            } else {
                b = right;
            }
        }
        self.stress(0.5 * (a + b)).abs()
    }
}

/// The curved beam of single plies as finite elements over the radius.
struct Beam {
    /// Two sections per element.
    radii: Vec<f64>,
    stresses: Vec<f64>,
    scale: f64,
}

impl Beam {
    fn new(plies: &[(&CltLayer, &Material)], hoop: usize, inner: f64, moment: f64) -> Result<Self, DetailError> {
        let elements = plies.len() * ELEMENTS;
        let nodes = 2 * elements + 1;
        let mut r = vec![inner];
        for (layer, _) in plies {
            let start = r[r.len() - 1];
            r.extend((1..=ELEMENTS).map(|j| start + layer.thickness * j as f64 / ELEMENTS as f64));
        }
        let middle = 0.5 * (inner + r[elements]);

        // Compliance of the unknowns S as a band, their coupling with the
        // global unknowns and the part of those alone.
        let mut band = vec![[0.0; 3]; nodes];
        let mut coupling = vec![[0.0; GLOBAL]; nodes];
        let mut global = [[0.0; GLOBAL + 1]; GLOBAL];
        for e in 0..elements {
            let (layer, material) = plies[e / ELEMENTS];
            // In the order around the corner, along the width, shear.
            let order = [hoop, 1 - hoop, 2];
            let global_q = layer.q_matrix_global();
            let q = order.map(|i| order.map(|j| global_q[i][j]));
            let half = 0.5 * (r[e + 1] - r[e]);
            if half == 0.0 {
                // A ply without thickness: S does not change across it.
                for node in 2 * e + 1..=2 * e + 2 {
                    band[node][0] += 1.0;
                    band[node][1] -= 1.0;
                    band[node - 1][0] += 1.0;
                }
                continue;
            }
            for (s, weight) in [(-0.6f64.sqrt(), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)] {
                let radius = 0.5 * (r[e] + r[e + 1]) + s * half;
                let weight = weight * half;
                let shape = [0.5 * s * (s - 1.0), 1.0 - s * s, 0.5 * s * (s + 1.0)];
                let slope = [(s - 0.5) / half, -2.0 * s / half, (s + 0.5) / half];
                let width = [1.0, radius - middle, 1.0, radius - middle];
                for a in 0..3 {
                    for b in 0..=a {
                        band[2 * e + a][a - b] +=
                            weight * (radius * slope[a] * slope[b] / q[0][0] + shape[a] * shape[b] / (radius * material.e_nor));
                    }
                    for g in 0..4 {
                        coupling[2 * e + a][g] -= weight * radius * slope[a] * q[0][COMPONENT[g]] * width[g] / q[0][0];
                    }
                    coupling[2 * e + a][ROTATION] -= weight * shape[a];
                }
                for g in 0..4 {
                    for h in 0..4 {
                        let (i, j) = (COMPONENT[g], COMPONENT[h]);
                        global[g][h] -= weight * radius * width[g] * width[h] * (q[i][j] - q[i][0] * q[0][j] / q[0][0]);
                    }
                }
            }
        }
        // The inner and the outer surface are free.
        for node in [0, nodes - 1] {
            band[node] = [1.0, 0.0, 0.0];
            coupling[node] = [0.0; GLOBAL];
        }
        band[1][1] = 0.0;
        band[2][2] = 0.0;
        // ∫ S dr = M
        global[ROTATION][GLOBAL] = -moment;
        let eliminated = solve_band(&band, &coupling);
        for g in 0..GLOBAL {
            for h in 0..GLOBAL {
                for node in 0..nodes {
                    global[g][h] -= coupling[node][g] * eliminated[node][h];
                }
            }
        }
        let globals = solve_dense(global);
        let mut sum = 0.0;
        let mut force = vec![0.0; nodes];
        for node in 0..nodes {
            for g in 0..GLOBAL {
                force[node] -= eliminated[node][g] * globals[g];
            }
            sum -= coupling[node][ROTATION] * force[node];
        }
        if !((sum - moment).abs() <= TOLERANCE * moment.abs()) {
            return Err(DetailError::Equilibrium);
        }

        let radii: Vec<f64> =
            (0..nodes).map(|i| if i.is_multiple_of(2) { r[i / 2] } else { 0.5 * (r[i / 2] + r[i / 2 + 1]) }).collect();
        let stresses: Vec<f64> = force.iter().zip(&radii).map(|(s, r)| s / r).collect();
        let scale = stresses.iter().fold(0.0f64, |max, s| max.max(s.abs()));
        if !scale.is_finite() {
            return Err(DetailError::Equilibrium);
        }
        Ok(Beam { radii, stresses, scale })
    }

    /// Radius and value of the largest tensile stress in a ply, counted from
    /// the inside, with both edges.
    fn peak(&self, layer: usize) -> (f64, f64) {
        let first = layer * 2 * ELEMENTS;
        let last = first + 2 * ELEMENTS;
        let mut best = first;
        for i in first..=last {
            if self.stresses[i] > self.stresses[best] {
                best = i;
            }
        }
        if best == first || best == last {
            return (self.radii[best], self.stresses[best]);
        }
        // A parabola through three points of one ply, where the curve is smooth.
        let (left, middle, right) = (self.stresses[best - 1], self.stresses[best], self.stresses[best + 1]);
        let curvature = left - 2.0 * middle + right;
        let shift = if curvature == 0.0 { 0.0 } else { 0.5 * (left - right) / curvature };
        (self.radii[best] + shift * (self.radii[best + 1] - self.radii[best]), middle - 0.25 * (left - right) * shift)
    }
}

/// Solves a symmetric band system with two secondary diagonals.
fn solve_band(band: &[[f64; 3]], right: &[[f64; GLOBAL]]) -> Vec<[f64; GLOBAL]> {
    let n = band.len();
    let mut factor = vec![[0.0; 3]; n];
    let mut x = vec![[0.0; GLOBAL]; n];
    for i in 0..n {
        let width = i.min(2);
        for k in (0..=width).rev() {
            let mut sum = band[i][k];
            for m in k + 1..=width {
                sum -= factor[i][m] * factor[i - k][m - k];
            }
            factor[i][k] = if k == 0 { sum.sqrt() } else { sum / factor[i - k][0] };
        }
        for c in 0..GLOBAL {
            let mut sum = right[i][c];
            for m in 1..=width {
                sum -= factor[i][m] * x[i - m][c];
            }
            x[i][c] = sum / factor[i][0];
        }
    }
    for i in (0..n).rev() {
        for c in 0..GLOBAL {
            let mut sum = x[i][c];
            for m in 1..=2.min(n - 1 - i) {
                sum -= factor[i + m][m] * x[i + m][c];
            }
            x[i][c] = sum / factor[i][0];
        }
    }
    x
}

/// Gaussian elimination with pivoting; the right side is the last column.
fn solve_dense(mut matrix: [[f64; GLOBAL + 1]; GLOBAL]) -> [f64; GLOBAL] {
    for k in 0..GLOBAL {
        let mut pivot = k;
        for i in k + 1..GLOBAL {
            if matrix[i][k].abs() > matrix[pivot][k].abs() {
                pivot = i;
            }
        }
        matrix.swap(pivot, k);
        let row = matrix[k];
        for other in &mut matrix[k + 1..] {
            let factor = other[k] / row[k];
            for j in k..=GLOBAL {
                other[j] -= factor * row[j];
            }
        }
    }
    let mut x = [0.0; GLOBAL];
    for i in (0..GLOBAL).rev() {
        let mut sum = matrix[i][GLOBAL];
        for j in i + 1..GLOBAL {
            sum -= matrix[i][j] * x[j];
        }
        x[i] = sum / matrix[i][i];
    }
    x
}
