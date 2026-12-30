//! A face: its plies from bottom to top and its stiffness.
//! Reference: eLamX2/Sandwich/src/de/elamx/sandwich/Face.java

use super::SandwichError;
use crate::clt::CltLayer;
use crate::model::{Laminate, Material};
use elamx_sandwich_kernel::element::rotate;
use elamx_sandwich_kernel::Ply;
use std::collections::HashMap;

pub type Mat3 = [[f64; 3]; 3];

pub struct Face<'a> {
    /// From bottom to top.
    pub layers: Vec<(CltLayer, &'a Material)>,
    pub thickness: f64,
    /// Stiffness about the middle of the face.
    pub a: Mat3,
    pub b: Mat3,
    pub d: Mat3,
}

impl<'a> Face<'a> {
    /// `mirrored`: the first ply lies at the bottom rather than on top.
    pub fn new(laminate: &Laminate, materials: &'a HashMap<String, Material>, mirrored: bool) -> Result<Face<'a>, SandwichError> {
        let mut layers = Vec::new();
        for ply in laminate.all_layers() {
            let material = materials.get(ply.material_id).ok_or_else(|| SandwichError::MissingMaterial { material: ply.material_id.to_string() })?;
            if !(ply.thickness > 0.0) || !ply.thickness.is_finite() || !ply.angle.is_finite() {
                return Err(SandwichError::Value { field: "layer".to_string() });
            }
            // Before anything divides by them
            stiffness(material)?;
            let mut layer = CltLayer::new(ply.angle, ply.thickness, material, ply.criterion_id.map(str::to_string));
            layer.set_extra_criteria(ply.extra_criteria.to_vec());
            layer.number = ply.number;
            layer.embedded = ply.embedded;
            layer.embedded_thickness = ply.embedded_thickness;
            layers.push((layer, material));
        }
        if layers.is_empty() {
            return Err(SandwichError::NoLayers);
        }
        // In eLamX the first ply is the top one
        if !mirrored {
            layers.reverse();
        }
        let thickness: f64 = layers.iter().map(|(l, _)| l.thickness).sum();
        let mut face = Face { layers, thickness, a: [[0.0; 3]; 3], b: [[0.0; 3]; 3], d: [[0.0; 3]; 3] };
        let mut bottom = -thickness / 2.0;
        for (layer, _) in &face.layers {
            let top = bottom + layer.thickness;
            let q = layer.q_matrix_global();
            for i in 0..3 {
                for j in 0..3 {
                    face.a[i][j] += q[i][j] * (top - bottom);
                    face.b[i][j] += q[i][j] * (top * top - bottom * bottom) / 2.0;
                    face.d[i][j] += q[i][j] * (top * top * top - bottom * bottom * bottom) / 3.0;
                }
            }
            bottom = top;
        }
        Ok(face)
    }

    /// The plies for the finite elements.
    ///
    /// * `rotation` - of the mesh against the plate, degrees
    /// * `upside_down` - from top to bottom
    pub fn plies(&self, rotation: f64, upside_down: bool) -> Result<Vec<Ply>, SandwichError> {
        let ply = |(layer, material): &(CltLayer, &Material)| {
            stiffness(material).map(|c| Ply { t: layer.thickness, c: rotate(&c, layer.angle_deg - rotation), prestress: [0.0; 3] })
        };
        let mut plies: Vec<Ply> = self.layers.iter().map(ply).collect::<Result<_, _>>()?;
        if upside_down {
            plies.reverse();
        }
        Ok(plies)
    }

    pub fn area_weight(&self) -> f64 {
        self.layers.iter().map(|(l, _)| l.thickness * l.rho).sum()
    }

    /// Bending stiffness in one direction about the neutral axis.
    pub fn bending(&self, angle: f64) -> f64 {
        let coupling = along(&self.b, angle);
        along(&self.d, angle) - coupling * coupling / along(&self.a, angle)
    }

    /// Forces from the strains at the bottom, in the middle and on top.
    pub fn forces(&self, strain: &[[f64; 3]; 3]) -> [f64; 3] {
        [0, 1, 2].map(|i| (0..3).map(|j| self.a[i][j] * strain[1][j] + self.b[i][j] * (strain[2][j] - strain[0][j]) / self.thickness).sum())
    }
}

/// eLamX knows only the constants for plane stress. The others hardly matter in
/// thin plies but have to make a possible material together: E3 = E2,
/// nu13 = nu12, nu23 = 0.4; for an isotropic material nu23 = nu12.
fn stiffness(m: &Material) -> Result<[[f64; 6]; 6], SandwichError> {
    let (e1, e2, nu12, g12) = (m.e_par, m.e_nor, m.nue12, m.g);
    let isotropic = (e1 - e2).abs() < 1.0e-3 * e1 && (g12 - e1 / (2.0 * (1.0 + nu12))).abs() < 1.0e-2 * g12;
    let (mut nu13, mut nu23) = (nu12, if isotropic { nu12 } else { 0.4 });
    let determinant = 1.0 - nu12 * nu12 * e2 / e1 - nu23 * nu23 - nu13 * nu13 * e2 / e1 - 2.0 * nu12 * nu13 * nu23 * e2 / e1;
    if determinant < 0.05 {
        (nu13, nu23) = (0.0, 0.0);
    }
    let g13 = if m.g13 > 0.0 { m.g13 } else { g12 };
    let g23 = match () {
        () if m.g23 > 0.0 => m.g23,
        () if isotropic => g12,
        () => e2 / (2.0 * (1.0 + nu23)),
    };
    elamx_sandwich_kernel::Material { e: [e1, e2, e2], nu: [nu12, nu13, nu23], g: [g12, g13, g23] }.stiffness().ok_or(SandwichError::Material)
}

/// Stiffness in one direction with the strain across it held.
fn along(stiffness: &Mat3, angle: f64) -> f64 {
    let (s, c) = angle.sin_cos();
    let e = [c * c, s * s, 2.0 * s * c];
    (0..3).map(|i| (0..3).map(|j| e[i] * stiffness[i][j] * e[j]).sum::<f64>()).sum()
}
