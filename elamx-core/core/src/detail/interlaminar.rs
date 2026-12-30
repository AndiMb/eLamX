//! Shear stresses between the plies due to transverse forces and the shear
//! stiffness of a laminate, from the equilibrium through the thickness for
//! cylindrical bending in x and y (Rohwer 1988; Rolfes and Rohwer, Int. J.
//! Numer. Meth. Eng. 40 (1997) 51-60).
//!
//! This follows the classical laminate theory and changes none of its results.
//! Reference: `InterlaminarShear.java`.

use super::{core, DetailError, DetailNote, MaterialProperty};
use crate::clt::CltLaminate;
use crate::mathtools::{mat_mult, Matrix};
use crate::model::{Material, R13, R23};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Accepted relative deviation of the equilibrium.
const TOLERANCE: f64 = 1.0e-9;

/// Transverse forces in N/mm.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
#[serde(default)]
pub struct TransverseForces {
    pub q_x: f64,
    pub q_y: f64,
}

impl TransverseForces {
    pub fn is_zero(&self) -> bool {
        self.q_x == 0.0 && self.q_y == 0.0
    }
}

/// A stress in a ply: `c[0] + c[1] s + c[2] s^2` with s from -1 at the bottom
/// to 1 at the top.
pub type Parabola = [f64; 3];

pub(super) fn evaluate(c: &Parabola, s: f64) -> f64 {
    c[0] + s * (c[1] + s * c[2])
}

fn combine(a: &Parabola, factor_a: f64, b: &Parabola, factor_b: f64) -> Parabola {
    std::array::from_fn(|i| a[i] * factor_a + b[i] * factor_b)
}

/// One stress in a ply, in MPa.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ShearStress {
    pub top: f64,
    pub middle: f64,
    pub bottom: f64,
    /// The one with the largest magnitude, with its sign.
    pub extreme: f64,
    /// For the curve over the thickness; see [`Parabola`].
    pub coefficients: Parabola,
}

impl ShearStress {
    fn new(coefficients: Parabola) -> Self {
        let at = |s| evaluate(&coefficients, s);
        let [_, linear, square] = coefficients;
        let vertex = if square == 0.0 { 1.0 } else { (-linear / (2.0 * square)).clamp(-1.0, 1.0) };
        let mut extreme = at(vertex);
        for s in [-1.0, 1.0] {
            if at(s).abs() > extreme.abs() {
                extreme = at(s);
            }
        }
        ShearStress { top: at(1.0), middle: at(0.0), bottom: at(-1.0), extreme, coefficients }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct InterlaminarPly {
    pub layer_number: usize,
    /// Height of the middle of the ply, in mm, and its thickness.
    pub z: f64,
    pub thickness: f64,
    pub tau_xz: ShearStress,
    pub tau_yz: ShearStress,
    pub tau_13: ShearStress,
    pub tau_23: ShearStress,
    /// `None` without strengths and in a ply without shear.
    pub reserve_factor: Option<f64>,
    /// Height where that occurs, in mm.
    pub critical_z: Option<f64>,
    /// Whether R13 or R23 of the material is missing.
    pub strength_missing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct InterlaminarResult {
    /// In the order of the laminate.
    pub plies: Vec<InterlaminarPly>,
    /// Shear stiffness H in N/mm; `None` if G13 or G23 is missing.
    pub stiffness: Option<[[f64; 2]; 2]>,
    /// Shear correction factors k1 and k2; `None` as for H.
    pub correction: Option<[f64; 2]>,
    /// Index in `plies` of the smallest reserve factor. `None` if that is not
    /// known for every ply or nothing is loaded.
    pub critical: Option<usize>,
    pub notes: Vec<DetailNote>,
    /// F(z) at the top, in the middle and at the bottom of each ply.
    #[serde(skip)]
    pub(super) flow: Vec<[Matrix; 3]>,
}

/// The value of a material that is greater than zero; 0 means not given.
fn given(value: f64) -> Option<f64> {
    (value > 0.0).then_some(value)
}

pub(super) fn material<'a>(materials: &'a HashMap<String, Material>, id: &str) -> Result<&'a Material, DetailError> {
    materials.get(id).ok_or_else(|| core(format!("material '{id}' not found")))
}

pub(super) fn strength(material: &Material, key: &str) -> Option<f64> {
    given(material.additional_values.get(key).copied().unwrap_or(0.0))
}

pub fn calculate(
    laminate: &CltLaminate,
    materials: &HashMap<String, Material>,
    forces: &TransverseForces,
) -> Result<InterlaminarResult, DetailError> {
    super::check_laminate(laminate)?;
    let TransverseForces { q_x, q_y } = *forces;
    super::allowed("q_x", q_x, true)?;
    super::allowed("q_y", q_y, true)?;
    let layers = laminate.layers();
    let flow = force_flow(laminate)?;

    let mut missing_stiffness = Vec::new();
    let mut missing_strength = Vec::new();
    let mut plies = Vec::with_capacity(layers.len());
    let mut compliance = [[0.0; 2]; 2];
    let mut shear = [0.0; 2];
    let gauss = [(-0.6f64.sqrt(), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)];
    for (layer, f) in layers.iter().zip(&flow) {
        let material = material(materials, layer.material_id())?;
        let (sin, cos) = layer.angle_deg.to_radians().sin_cos();
        // Row: tau_xz, tau_yz; column: Q_x, Q_y.
        let p = [[f[0][0], f[2][1]], [f[2][0], f[1][1]]];
        let xz = combine(&p[0][0], q_x, &p[0][1], q_y);
        let yz = combine(&p[1][0], q_x, &p[1][1], q_y);
        let s13 = combine(&xz, cos, &yz, sin);
        let s23 = combine(&xz, -sin, &yz, cos);

        let property = |list: &mut Vec<MaterialProperty>, name: &str, value: Option<f64>| {
            let entry = MaterialProperty { property: name.to_string(), material: material.name.clone() };
            if value.is_none() && !list.contains(&entry) {
                list.push(entry);
            }
            value
        };
        let moduli = (
            property(&mut missing_stiffness, "g13", given(material.g13)),
            property(&mut missing_stiffness, "g23", given(material.g23)),
        );
        let strengths = (
            property(&mut missing_strength, "r13", strength(material, R13)),
            property(&mut missing_strength, "r23", strength(material, R23)),
        );

        let mut ply = InterlaminarPly {
            layer_number: layer.number,
            z: layer.zm,
            thickness: layer.thickness,
            tau_xz: ShearStress::new(xz),
            tau_yz: ShearStress::new(yz),
            tau_13: ShearStress::new(s13),
            tau_23: ShearStress::new(s23),
            reserve_factor: None,
            critical_z: None,
            strength_missing: true,
        };
        if let (Some(r13), Some(r23)) = strengths {
            ply.strength_missing = false;
            let (effort, s) = largest_effort(&s13.map(|c| c / r13), &s23.map(|c| c / r23));
            if effort > 0.0 {
                ply.reserve_factor = Some(1.0 / effort);
                ply.critical_z = Some(layer.zm + 0.5 * s * layer.thickness);
            }
        }
        plies.push(ply);

        if let (Some(g13), Some(g23)) = moduli {
            let coupling = sin * cos * (1.0 / g13 - 1.0 / g23);
            let flexibility = [
                [cos * cos / g13 + sin * sin / g23, coupling],
                [coupling, sin * sin / g13 + cos * cos / g23],
            ];
            for (s, weight) in gauss {
                let p = p.map(|row| row.map(|c| evaluate(&c, s)));
                for row in 0..2 {
                    for col in 0..2 {
                        for k in 0..2 {
                            for l in 0..2 {
                                compliance[row][col] += 0.5 * layer.thickness * weight * p[k][row] * flexibility[k][l] * p[l][col];
                            }
                        }
                    }
                }
            }
            shear[0] += layer.thickness * (cos * cos * g13 + sin * sin * g23);
            shear[1] += layer.thickness * (sin * sin * g13 + cos * cos * g23);
        }
    }

    let stiffness = missing_stiffness.is_empty().then(|| {
        let [[a, b], [c, d]] = compliance;
        let det = a * d - b * c;
        [[d / det, -b / det], [-c / det, a / det]]
    });
    let correction = stiffness.map(|h| [h[0][0] / shear[0], h[1][1] / shear[1]]);
    let numbers = stiffness.iter().flatten().flatten().chain(plies.iter().flat_map(|p| [&p.tau_13.extreme, &p.tau_23.extreme]));
    if numbers.into_iter().any(|v| !v.is_finite()) {
        return Err(DetailError::Equilibrium);
    }
    let mut critical: Option<usize> = None;
    if missing_strength.is_empty() {
        for (i, ply) in plies.iter().enumerate() {
            let Some(factor) = ply.reserve_factor else { continue };
            if critical.is_none_or(|c| Some(factor) < plies[c].reserve_factor) {
                critical = Some(i);
            }
        }
    }

    let mut notes = Vec::new();
    if !missing_stiffness.is_empty() {
        notes.push(DetailNote::MissingStiffness { properties: missing_stiffness });
    }
    if !missing_strength.is_empty() && (q_x != 0.0 || q_y != 0.0) {
        notes.push(DetailNote::MissingInterlaminarStrength { properties: missing_strength });
    }
    if !laminate.is_symmetric() {
        notes.push(DetailNote::MembraneForces);
    }
    notes.push(DetailNote::ShearScope);
    let flow = flow.iter().map(|f| [1.0, 0.0, -1.0].map(|s| f.iter().map(|row| row.iter().map(|c| evaluate(c, s)).collect()).collect()));
    let flow = flow.collect();
    Ok(InterlaminarResult { plies, stiffness, correction, critical, notes, flow })
}

/// F(z) = -∫ Q (b + z d) dz from the lower side, for each ply in the order of
/// the laminate. Row: stress x, y, xy; column: moment x, y, xy.
fn force_flow(laminate: &CltLaminate) -> Result<Vec<[[Parabola; 3]; 3]>, DetailError> {
    let (b, d) = (laminate.b_inv_block(), laminate.d_inv_block());
    let mut lower = [[0.0f64; 3]; 3];
    let mut integral = [[0.0f64; 3]; 3];
    let mut scale = 0.0f64;
    let mut flow = Vec::with_capacity(laminate.layers().len());
    // The last ply lies at the bottom.
    for layer in laminate.layers().iter().rev() {
        let half = 0.5 * layer.thickness;
        let q = layer.q_matrix_global();
        let (qb, qd) = (mat_mult(&q, &b), mat_mult(&q, &d));
        let mut f = [[[0.0; 3]; 3]; 3];
        for row in 0..3 {
            for col in 0..3 {
                let linear = -half * (qb[row][col] + layer.zm * qd[row][col]);
                let square = -0.5 * half * half * qd[row][col];
                let c = [lower[row][col] + linear - square, linear, square];
                f[row][col] = c;
                lower[row][col] = evaluate(&c, 1.0);
                integral[row][col] += 2.0 * half * (c[0] + c[2] / 3.0);
                scale = scale.max(c[0].abs()).max(lower[row][col].abs());
            }
        }
        flow.push(f);
    }
    flow.reverse();
    // The upper side is free, and the stresses make up the unit moments.
    for row in 0..3 {
        for col in 0..3 {
            let unit = if row == col { 1.0 } else { 0.0 };
            if !(lower[row][col].abs() <= TOLERANCE * scale) || !((integral[row][col] - unit).abs() <= TOLERANCE) {
                return Err(DetailError::Equilibrium);
            }
        }
    }
    Ok(flow)
}

/// The largest sqrt(a^2 + b^2) in a ply and its place s. This is a polynomial
/// of the fourth degree, whose maximum need not be at a vertex of a or b.
fn largest_effort(a: &Parabola, b: &Parabola) -> (f64, f64) {
    // Half the derivative of a^2 + b^2.
    let slope = [
        a[0] * a[1] + b[0] * b[1],
        a[1] * a[1] + 2.0 * a[0] * a[2] + b[1] * b[1] + 2.0 * b[0] * b[2],
        3.0 * (a[1] * a[2] + b[1] * b[2]),
        2.0 * (a[2] * a[2] + b[2] * b[2]),
    ];
    let mut best = (0.0, -1.0);
    for s in extrema(&slope) {
        let effort = evaluate(a, s).hypot(evaluate(b, s));
        if effort > best.0 {
            best = (effort, s);
        }
    }
    best
}

/// Both ends and the roots of a polynomial of the third degree between them.
fn extrema(c: &[f64; 4]) -> Vec<f64> {
    let cubic = |s: f64| c[0] + s * (c[1] + s * (c[2] + s * c[3]));
    // Between the roots of its derivative the polynomial is monotonic.
    let mut limits = vec![-1.0, 1.0];
    let (a, b) = (3.0 * c[3], 2.0 * c[2]);
    let root = (b * b - 4.0 * a * c[1]).sqrt();
    let q = -0.5 * (b + root.copysign(b));
    limits.extend([q / a, c[1] / q].into_iter().filter(|s: &f64| s.abs() < 1.0));
    limits.sort_by(f64::total_cmp);
    let mut extrema = limits.clone();
    for pair in limits.windows(2) {
        let (mut lower, mut upper) = (pair[0], pair[1]);
        let start = cubic(lower);
        if start * cubic(upper) < 0.0 {
            for _ in 0..60 {
                let middle = 0.5 * (lower + upper);
                if start * cubic(middle) > 0.0 {
                    lower = middle;
                } else {
                    upper = middle;
                }
            }
            extrema.push(0.5 * (lower + upper));
        }
    }
    extrema
}
