//! An upper bound on the buckling load of every laminate that begins with
//! given plies. A search may leave out whole branches with it.
//!
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/BucklingBound.java
//!
//! The plies still open are replaced by a material stiffer than the real one at
//! each of the allowed angles, in the sense of matrices: `Q_stiff - Q(angle)` is
//! positive semidefinite. The bending stiffness then grows for any choice, and
//! with it the critical load, whose Rayleigh quotient has the stiffness on top.

use super::boundary::BoundaryCondition;
use super::buckling::BucklingInput;
use crate::clt::CltLaminate;
use crate::model::{Laminate, Layer, Material};
use std::collections::HashMap;

/// Whether the bound holds for this plate: supported without rigid motions,
/// a D matrix that grows with the plies, and stiffeners that only stiffen. The
/// force in one that carries load depends on the laminate, and so does the
/// work of the load.
pub fn applies(input: &BucklingInput) -> bool {
    let supported = |bc| !matches!(bc, BoundaryCondition::FreeFree | BoundaryCondition::SimplyFree);
    input.d_matrix.grows_with_layer_stiffness()
        && supported(input.bc_x)
        && supported(input.bc_y)
        && input.stiffeners.iter().all(|s| {
            let g = &s.geometry;
            !(input.stiffeners_carry_load && g.e() * g.a() != 0.0) && g.e() * g.i() >= 0.0 && g.g() * g.j() >= 0.0
        })
}

/// The mean stiffness over all angles and their mirror images, enlarged until
/// it exceeds each single one. `None` for a material that is not positive
/// definite.
pub fn stiffest_material(material: &Material, angles: &[f64]) -> Option<Material> {
    let mut laminate = Laminate::new("", "");
    for angle in angles {
        laminate.layers.push(Layer::new("", "", &material.id, *angle, 1.0));
    }
    let catalogue = HashMap::from([(material.id.clone(), material.clone())]);
    let clt = CltLaminate::new(&laminate, &catalogue).ok()?;
    let stiffnesses: Vec<_> = clt.layers().iter().map(|layer| layer.q_matrix_global()).collect();
    let mean = |i: usize, j: usize| stiffnesses.iter().map(|q| q[i][j]).sum::<f64>() / angles.len() as f64;
    let (q11, q22, q12, q66) = (mean(0, 0), mean(1, 1), mean(0, 1), mean(2, 2));
    if !(q11 > 0.0 && q66 > 0.0 && q11 * q22 - q12 * q12 > 0.0) {
        return None;
    }
    // Cholesky factor of the mean, which has no 16 and 26 terms.
    let l11 = q11.sqrt();
    let l21 = q12 / l11;
    let l22 = (q22 - l21 * l21).sqrt();
    let l33 = q66.sqrt();
    let mut factor = 0.0f64;
    for q in &stiffnesses {
        // C = L^-1 Q L^-t; its largest eigenvalue is the factor needed.
        let c11 = q[0][0] / (l11 * l11);
        let c12 = (q[0][1] - l21 * q[0][0] / l11) / (l11 * l22);
        let c22 = (q[1][1] - 2.0 * l21 * q[0][1] / l11 + l21 * l21 * q[0][0] / (l11 * l11)) / (l22 * l22);
        let c13 = q[0][2] / (l11 * l33);
        let c23 = (q[1][2] - l21 * q[0][2] / l11) / (l22 * l33);
        let c33 = q[2][2] / (l33 * l33);
        factor = factor.max(largest_eigenvalue([c11, c22, c33], [c12, c13, c23]));
    }
    factor *= 1.0 + 1.0e-9;
    let (q11, q22, q12, q66) = (q11 * factor, q22 * factor, q12 * factor, q66 * factor);
    factor
        .is_finite()
        .then(|| Material::new("", "", q11 - q12 * q12 / q22, q22 - q12 * q12 / q11, q12 / q22, q66, 0.0))
}

/// Largest eigenvalue of a symmetric 3x3 matrix from its diagonal and the
/// elements 12, 13, 23.
fn largest_eigenvalue(diagonal: [f64; 3], [a12, a13, a23]: [f64; 3]) -> f64 {
    let mean = diagonal.iter().sum::<f64>() / 3.0;
    let [b11, b22, b33] = diagonal.map(|a| a - mean);
    let p = ((b11 * b11 + b22 * b22 + b33 * b33 + 2.0 * (a12 * a12 + a13 * a13 + a23 * a23)) / 6.0).sqrt();
    if p == 0.0 {
        return mean;
    }
    let det = b11 * (b22 * b33 - a23 * a23) - a12 * (a12 * b33 - a23 * a13) + a13 * (a12 * a23 - b22 * a13);
    let r = (det / (2.0 * p * p * p)).clamp(-1.0, 1.0);
    mean + 2.0 * p * (r.acos() / 3.0).cos()
}
