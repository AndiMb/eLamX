//! Laminate-level ABD-matrix assembly.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory/src/de/elamx/clt/CLT_Laminate.java

use super::layer::CltLayer;
use crate::mathtools::{self, Matrix};
use crate::model::{Laminate, Material};
use std::collections::HashMap;

const EPS: f64 = 1e-12;

/// Assembled ABD stiffness matrix and derived engineering constants for a
/// fully resolved laminate stack. Built once from a [`Laminate`] and its
/// material catalog; a snapshot, independent of both afterwards (this module
/// is a stateless calculation engine, not a live, listener-driven object graph).
#[derive(Debug, Clone)]
pub struct CltLaminate {
    a: Matrix,
    b: Matrix,
    d: Matrix,
    abd: Matrix,
    abd_inv: Matrix,
    tges: f64,
    is_symmetric: bool,
    beta_d: f64,
    nu_d: f64,
    gamma_d: f64,
    delta_d: f64,
    layers: Vec<CltLayer>,
}

/// Mass moments of inertia (only meaningful for symmetric laminates, matching
/// the Java original's restriction).
#[derive(Debug, Clone, Copy)]
pub struct MassMoments {
    pub i0: f64,
    pub i1: f64,
    pub i2: f64,
}

/// One layer's contribution to the assembled A/B/D matrices - i.e. the exact
/// per-layer terms that get summed in [`CltLaminate::new`], surfaced so a UI
/// can show *how* the laminate stiffness is built up ply by ply instead of
/// only the final sum.
#[derive(Debug, Clone)]
pub struct LayerContribution {
    pub layer_number: usize,
    pub angle_deg: f64,
    pub thickness: f64,
    pub zm: f64,
    /// Material and failure criterion of this ply, so a consumer can look up
    /// what the ply is made of without re-deriving the symmetry expansion -
    /// the expanded stack exists only in here.
    pub material_id: String,
    pub criterion_id: Option<String>,
    pub q_global: Matrix,
    pub a_contribution: Matrix,
    pub b_contribution: Matrix,
    pub d_contribution: Matrix,
}

/// A single layer's `Qglo*t`-derived contribution to the A/B/D matrices.
/// Shared by [`CltLaminate::new`] (which sums these) and
/// [`CltLaminate::layer_contributions`] (which reports them individually), so
/// the underlying formula exists in exactly one place.
fn layer_abd_contribution(q_global: &Matrix, thickness: f64, zm: f64) -> (Matrix, Matrix, Matrix) {
    let mut a = vec![vec![0.0; 3]; 3];
    let mut b = vec![vec![0.0; 3]; 3];
    let mut d = vec![vec![0.0; 3]; 3];
    for m in 0..3 {
        for n in 0..3 {
            let temp = q_global[m][n] * thickness;
            a[m][n] = temp;
            b[m][n] = temp * zm;
            d[m][n] = temp * (thickness * thickness / 12.0 + zm * zm);
        }
    }
    (a, b, d)
}

/// Why there is no stiffness matrix to calculate with. Inadmissible material
/// data, swapped moduli for instance, would otherwise give a matrix that is not
/// positive definite, and from it finite but meaningless results.
///
/// Plies are counted from 1, in stacking order.
#[derive(Debug, Clone, PartialEq)]
pub enum LaminateError {
    /// A layer referenced a material id that isn't present in the material
    /// catalog passed to [`CltLaminate::new`]. Reported as an error rather than
    /// a panic, since the id and the catalog may come from outside this crate
    /// (e.g. a JSON request at the WASM boundary) where nothing already
    /// guarantees consistency between the two.
    MissingMaterial(String),
    /// Negative or not finite.
    Thickness { ply: usize },
    /// A load level of a criterion that is not above 0 and at most
    /// `model::MAX_LEVEL`.
    Level { ply: usize },
    /// E1 not positive, or E2 or G12 negative.
    Moduli { material: String },
    /// |nue12| not smaller than sqrt(E1 / E2).
    Poisson { material: String, nue12: f64, limit: f64 },
    /// The angle, the offset or an expansion coefficient is not finite.
    NotFinite { ply: usize },
    /// At least one load meets no stiffness.
    Singular,
}

impl std::fmt::Display for LaminateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LaminateError::MissingMaterial(id) => write!(f, "material '{id}' not found"),
            LaminateError::Thickness { ply } => write!(f, "the thickness of ply {ply} must not be negative"),
            LaminateError::Level { ply } => write!(
                f,
                "the load levels of ply {ply} must be greater than 0 and at most {}",
                crate::model::MAX_LEVEL
            ),
            LaminateError::Moduli { material } => write!(
                f,
                "the stiffnesses of the material '{material}' are not admissible: E1 must be greater than 0, E2 and G12 must not be negative"
            ),
            LaminateError::Poisson { material, nue12, limit } => write!(
                f,
                "the material '{material}' is not admissible: |nue12| = {nue12} must be smaller than sqrt(E1/E2) = {limit}. Are E1 and E2 swapped?"
            ),
            LaminateError::NotFinite { ply } => write!(
                f,
                "the angle, the offset or an expansion coefficient of ply {ply} is not a finite number"
            ),
            LaminateError::Singular => write!(
                f,
                "the laminate has no stiffness against at least one load; check thicknesses, stiffnesses and offset"
            ),
        }
    }
}

impl std::error::Error for LaminateError {}

/// Smallest pivot of the scaled ABD matrix up to which the solution is still
/// accurate.
const SINGULAR: f64 = 1.0e-13;

/// Whether the ply can be calculated with. Zero across the fibres and in shear
/// is allowed (netting analysis), as long as the laminate stays stiff.
fn check_ply(ply: usize, layer: &CltLayer, material: &Material, offset: f64) -> Result<(), LaminateError> {
    if !(layer.thickness >= 0.0 && layer.thickness.is_finite()) {
        return Err(LaminateError::Thickness { ply });
    }
    if !layer.levels().iter().all(|level| crate::model::is_level(*level)) {
        return Err(LaminateError::Level { ply });
    }
    // A request may leave the names out; the id still says which one it is.
    let label = || if material.name.is_empty() { layer.material_id().to_string() } else { material.name.clone() };
    let (e1, e2, g) = (material.e_par, material.e_nor, material.g);
    if !(e1 > 0.0 && e2 >= 0.0 && g >= 0.0 && e1.is_finite() && e2.is_finite() && g.is_finite()) {
        return Err(LaminateError::Moduli { material: label() });
    }
    let nue12 = material.nue12.abs();
    if !(nue12 * nue12 * e2 < e1) {
        return Err(LaminateError::Poisson { material: label(), nue12, limit: (e1 / e2).sqrt() });
    }
    let others = [
        layer.angle_deg, offset, material.alpha_t_par, material.alpha_t_nor, material.beta_par, material.beta_nor,
    ];
    if !others.iter().all(|v| v.is_finite()) {
        return Err(LaminateError::NotFinite { ply });
    }
    Ok(())
}

/// Cholesky factorisation of the matrix scaled to a unit diagonal, which makes
/// the answer independent of units and thickness.
fn is_positive_definite(matrix: &Matrix) -> bool {
    let mut l = [[0.0; 6]; 6];
    for i in 0..6 {
        for j in 0..=i {
            let mut sum = matrix[i][j] / matrix[i][i].sqrt() / matrix[j][j].sqrt();
            for k in 0..j {
                sum -= l[i][k] * l[j][k];
            }
            if i != j {
                l[i][j] = sum / l[j][j];
            } else if sum > SINGULAR {
                l[i][i] = sum.sqrt();
            } else {
                return false; // NaN as well
            }
        }
    }
    true
}

impl CltLaminate {
    /// Builds the ABD matrix from the laminate's fully expanded stacking
    /// sequence ([`Laminate::all_layers`]). `materials` must contain every
    /// material referenced by the laminate's layers, keyed by material id.
    /// Refuses everything that has no positive definite stiffness, except a
    /// laminate without layers.
    pub fn new(
        laminate: &Laminate,
        materials: &HashMap<String, Material>,
    ) -> Result<Self, LaminateError> {
        let resolved = laminate.all_layers();
        let mut layers: Vec<CltLayer> = resolved
            .iter()
            .map(|r| {
                let material = materials
                    .get(r.material_id)
                    .ok_or_else(|| LaminateError::MissingMaterial(r.material_id.to_string()))?;
                let mut layer = CltLayer::new(
                    r.angle,
                    r.thickness,
                    material,
                    r.criterion_id.map(str::to_string),
                );
                // The key it is found by, whatever the material calls itself.
                layer.material_id = r.material_id.to_string();
                if !r.extra_criteria.is_empty() {
                    layer.set_extra_criteria(r.extra_criteria.to_vec());
                }
                let levels = std::iter::once(r.criterion_level).chain(r.extra_levels.iter().copied());
                if levels.clone().any(|level| level != 1.0) {
                    layer.set_levels(levels.collect());
                }
                check_ply(r.number, &layer, material, laminate.offset)?;
                Ok(layer)
            })
            .collect::<Result<Vec<_>, LaminateError>>()?;

        // Layer 0 sits at +tges/2 (plus any reference-plane offset); each
        // subsequent layer's mid-plane is stacked downward from there.
        let tges: f64 = layers.iter().map(|l| l.thickness).sum();
        let mut zold = tges / 2.0 + laminate.offset;
        for (i, layer) in layers.iter_mut().enumerate() {
            let t = layer.thickness;
            layer.zm = zold - t / 2.0;
            layer.number = resolved[i].number;
            layer.embedded = resolved[i].embedded;
            layer.embedded_thickness = resolved[i].embedded_thickness;
            zold -= t;
        }

        let mut a = vec![vec![0.0; 3]; 3];
        let mut b = vec![vec![0.0; 3]; 3];
        let mut d = vec![vec![0.0; 3]; 3];
        for layer in &layers {
            let q_glo = layer.q_matrix_global();
            let (a_i, b_i, d_i) = layer_abd_contribution(&q_glo, layer.thickness, layer.zm);
            for m in 0..3 {
                for n in 0..3 {
                    a[m][n] += a_i[m][n];
                    b[m][n] += b_i[m][n];
                    d[m][n] += d_i[m][n];
                }
            }
        }

        // The B-matrix vanishes (up to numerical noise) for a physically
        // symmetric laminate, even if the stored layer list itself isn't
        // symmetric (e.g. two 0.5mm layers behave like one 1mm layer).
        let mut a_max = 0.0_f64;
        let mut b_max = 0.0_f64;
        for m in 0..3 {
            for n in 0..=m {
                a_max = a_max.max(a[m][n].abs());
                b_max = b_max.max(b[m][n].abs());
            }
        }
        // With the thickness, so that neither it nor the unit decides.
        let is_symmetric = b_max < EPS * a_max * tges;

        let mut abd = vec![vec![0.0; 6]; 6];
        for ii in 0..3 {
            for jj in 0..=ii {
                abd[ii][jj] = a[ii][jj];
            }
        }
        for (ii, row) in b.iter().enumerate() {
            abd[ii + 3][0..3].copy_from_slice(row);
        }
        for ii in 0..3 {
            for jj in 0..=ii {
                abd[ii + 3][jj + 3] = d[ii][jj];
            }
        }
        for ii in 0..6 {
            for jj in (ii + 1)..6 {
                abd[ii][jj] = abd[jj][ii];
            }
        }

        if !layers.is_empty() && !is_positive_definite(&abd) {
            return Err(LaminateError::Singular);
        }

        let mut abd_inv = mathtools::get_inverse(&abd);
        // An empty laminate: the compliance is undefined as a whole.
        if !abd_inv.iter().flatten().all(|v| v.is_finite()) {
            abd_inv = vec![vec![f64::NAN; 6]; 6];
        }

        let beta_d = (d[0][1] + 2.0 * d[2][2]) / (d[0][0] * d[1][1]).sqrt();
        let nu_d = d[0][1] / (d[0][0] * d[1][1]).sqrt();
        let gamma_d = d[0][2] / (d[0][0].powi(3) * d[1][1]).powf(0.25);
        let delta_d = d[1][2] / (d[0][0] * d[1][1].powi(3)).powf(0.25);

        Ok(CltLaminate {
            a,
            b,
            d,
            abd,
            abd_inv,
            tges,
            is_symmetric,
            beta_d,
            nu_d,
            gamma_d,
            delta_d,
            layers,
        })
    }

    pub fn layers(&self) -> &[CltLayer] {
        &self.layers
    }
    /// For the analyses that rebuild a stack from copies of its plies, whose
    /// neighbours no longer tell what the original ones were.
    pub(crate) fn layers_mut(&mut self) -> &mut [CltLayer] {
        &mut self.layers
    }

    pub fn a_matrix(&self) -> &Matrix {
        &self.a
    }
    pub fn b_matrix(&self) -> &Matrix {
        &self.b
    }
    pub fn d_matrix(&self) -> &Matrix {
        &self.d
    }
    pub fn abd_matrix(&self) -> &Matrix {
        &self.abd
    }
    pub fn abd_inv_matrix(&self) -> &Matrix {
        &self.abd_inv
    }

    /// Whether the B-matrix vanishes numerically, i.e. whether the laminate
    /// *behaves* symmetrically - independent of [`Laminate::symmetric`], which
    /// only reflects the user's declared stacking intent.
    pub fn is_symmetric(&self) -> bool {
        self.is_symmetric
    }
    pub fn tges(&self) -> f64 {
        self.tges
    }
    pub fn beta_d(&self) -> f64 {
        self.beta_d
    }
    pub fn nu_d(&self) -> f64 {
        self.nu_d
    }
    pub fn gamma_d(&self) -> f64 {
        self.gamma_d
    }
    pub fn delta_d(&self) -> f64 {
        self.delta_d
    }

    /// Total area weight (mass per unit area) of the fully expanded stack.
    /// Equal to `Laminate::area_weight` for the same laminate/materials, since
    /// the expanded stack already contains each physical layer instance once.
    pub fn area_weight(&self) -> f64 {
        self.layers.iter().map(|l| l.rho * l.thickness).sum()
    }

    /// Top-left 3x3 block of the inverse ABD matrix (compliance for in-plane loads).
    pub fn a_inv_block(&self) -> Matrix {
        self.abd_inv[0..3]
            .iter()
            .map(|row| row[0..3].to_vec())
            .collect()
    }

    /// Top-right 3x3 block of the inverse ABD matrix (extension/bending coupling compliance).
    pub fn b_inv_block(&self) -> Matrix {
        self.abd_inv[0..3]
            .iter()
            .map(|row| row[3..6].to_vec())
            .collect()
    }

    /// Bottom-right 3x3 block of the inverse ABD matrix (compliance for bending loads).
    pub fn d_inv_block(&self) -> Matrix {
        self.abd_inv[3..6]
            .iter()
            .map(|row| row[3..6].to_vec())
            .collect()
    }

    // --- Engineering constants (see CLT_Laminate.java for the physical background) ---

    /// Extensional modulus E_x, without Poisson restraint.
    pub fn ex_simple(&self) -> f64 {
        1.0 / (self.abd_inv[0][0] * self.tges)
    }
    /// Extensional modulus E_y, without Poisson restraint.
    pub fn ey_simple(&self) -> f64 {
        1.0 / (self.abd_inv[1][1] * self.tges)
    }
    pub fn nuxy_simple(&self) -> f64 {
        -self.abd_inv[0][1] / self.abd_inv[0][0]
    }
    pub fn nuyx_simple(&self) -> f64 {
        -self.abd_inv[0][1] / self.abd_inv[1][1]
    }
    /// Shear modulus, without Poisson restraint.
    pub fn g_simple(&self) -> f64 {
        1.0 / (self.abd_inv[2][2] * self.tges)
    }

    /// Extensional modulus E_x, with Poisson restraint.
    pub fn ex_fixed(&self) -> f64 {
        self.a[0][0] / self.tges
    }
    /// Extensional modulus E_y, with Poisson restraint.
    pub fn ey_fixed(&self) -> f64 {
        self.a[1][1] / self.tges
    }
    pub fn nuxy_fixed(&self) -> f64 {
        -self.a[0][0] / self.a[0][1]
    }
    pub fn nuyx_fixed(&self) -> f64 {
        -self.a[0][0] / self.a[1][1]
    }
    /// Shear modulus, with Poisson restraint.
    pub fn g_fixed(&self) -> f64 {
        self.a[2][2] / self.tges
    }

    /// Bending modulus E_x, without Poisson restraint.
    pub fn ex_bend_simple(&self) -> f64 {
        12.0 / self.abd_inv[3][3] / self.tges.powi(3)
    }
    /// Bending modulus E_y, without Poisson restraint.
    pub fn ey_bend_simple(&self) -> f64 {
        12.0 / self.abd_inv[4][4] / self.tges.powi(3)
    }
    /// Bending shear modulus, without Poisson restraint.
    pub fn g_bend_simple(&self) -> f64 {
        12.0 / self.abd_inv[5][5] / self.tges.powi(3)
    }
    pub fn nuxy_bend_simple(&self) -> f64 {
        -self.abd_inv[3][4] / self.abd_inv[3][3]
    }
    pub fn nuyx_bend_simple(&self) -> f64 {
        -self.abd_inv[3][4] / self.abd_inv[4][4]
    }

    /// Bending modulus E_x, with Poisson restraint.
    pub fn ex_bend_fixed(&self) -> f64 {
        12.0 * self.d[0][0] / self.tges.powi(3)
    }
    /// Bending modulus E_y, with Poisson restraint.
    pub fn ey_bend_fixed(&self) -> f64 {
        12.0 * self.d[1][1] / self.tges.powi(3)
    }
    /// Bending shear modulus, with Poisson restraint.
    pub fn g_bend_fixed(&self) -> f64 {
        12.0 * self.d[2][2] / self.tges.powi(3)
    }
    pub fn nuxy_bend_fixed(&self) -> f64 {
        -self.d[0][1] / self.d[0][0]
    }
    pub fn nuyx_bend_fixed(&self) -> f64 {
        -self.d[0][1] / self.d[1][1]
    }

    /// "Normalized off-axis flexural moduli", Tsai & Hahn (1980): D over the
    /// second moment of area per unit width, `t^3 / 12`. For a homogeneous
    /// laminate they equal the moduli of the membrane state.
    pub fn normalized_off_axis_flexural_moduli(&self) -> Matrix {
        let inertia = self.tges * self.tges * self.tges / 12.0;
        self.d.iter().map(|row| row.iter().map(|d| d / inertia).collect()).collect()
    }

    /// Per-layer breakdown of the A/B/D matrix build-up, in stacking order.
    /// Summing each field across the returned vector reproduces
    /// [`CltLaminate::a_matrix`]/[`b_matrix`](CltLaminate::b_matrix)/[`d_matrix`](CltLaminate::d_matrix).
    pub fn layer_contributions(&self) -> Vec<LayerContribution> {
        self.layers
            .iter()
            .map(|layer| {
                let q_global = layer.q_matrix_global();
                let (a_contribution, b_contribution, d_contribution) =
                    layer_abd_contribution(&q_global, layer.thickness, layer.zm);
                LayerContribution {
                    layer_number: layer.number,
                    angle_deg: layer.angle_deg,
                    thickness: layer.thickness,
                    zm: layer.zm,
                    material_id: layer.material_id().to_string(),
                    criterion_id: layer.criterion_id().map(str::to_string),
                    q_global,
                    a_contribution,
                    b_contribution,
                    d_contribution,
                }
            })
            .collect()
    }

    /// Mass moments of inertia, only defined for symmetric laminates (matches
    /// the Java original, which returns `null` otherwise).
    pub fn mass_moments(&self) -> MassMoments {
        let mut i0 = 0.0;
        let mut i1 = 0.0;
        let mut i2 = 0.0;
        for layer in &self.layers {
            let t = layer.thickness;
            let zm = layer.zm;
            let temp = layer.rho * t;
            i0 += temp;
            i1 += temp * zm;
            i2 += temp * (t * t / 12.0 + zm * zm);
        }
        MassMoments { i0, i1, i2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Layer;

    fn material(id: &str) -> Material {
        Material::new(id, "UD", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9)
    }

    fn materials_map() -> HashMap<String, Material> {
        let mut m = HashMap::new();
        m.insert("mat".to_string(), material("mat"));
        m
    }

    #[test]
    fn balanced_cross_ply_has_equal_ax_and_ay() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "90", "mat", 90.0, 0.2));
        let clt = CltLaminate::new(&lam, &materials_map()).unwrap();
        assert!((clt.a_matrix()[0][0] - clt.a_matrix()[1][1]).abs() < 1e-6);
    }

    #[test]
    fn symmetric_layup_has_vanishing_b_matrix_and_matches_thickness() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "45", "mat", 45.0, 0.1));
        lam.layers.push(Layer::new("l2", "90", "mat", 90.0, 0.15));
        lam.symmetric = true;

        let clt = CltLaminate::new(&lam, &materials_map()).unwrap();
        assert!(clt.is_symmetric());
        assert!((clt.tges() - lam.thickness()).abs() < 1e-12);
    }

    #[test]
    fn abd_times_its_inverse_is_identity() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "30", "mat", 30.0, 0.15));
        lam.layers.push(Layer::new("l2", "-30", "mat", -30.0, 0.15));
        let clt = CltLaminate::new(&lam, &materials_map()).unwrap();

        let product = mathtools::mat_mult(clt.abd_matrix(), clt.abd_inv_matrix());
        for i in 0..6 {
            for j in 0..6 {
                let expected = if i == j { 1.0 } else { 0.0 };
                assert!((product[i][j] - expected).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn clt_area_weight_matches_model_area_weight() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "45", "mat", 45.0, 0.1));
        lam.layers.push(Layer::new("l2", "90", "mat", 90.0, 0.15));
        lam.symmetric = true;
        lam.with_middle_layer = true;

        let materials = materials_map();
        let clt = CltLaminate::new(&lam, &materials).unwrap();
        assert!((clt.area_weight() - lam.area_weight(&materials)).abs() < 1e-15);
    }

    #[test]
    fn non_symmetric_layup_is_not_symmetric() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "90", "mat", 90.0, 0.4));
        let clt = CltLaminate::new(&lam, &materials_map()).unwrap();
        assert!(!clt.is_symmetric());
    }

    #[test]
    fn layer_contributions_sum_to_the_assembled_abd_matrices() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers.push(Layer::new("l0", "0", "mat", 0.0, 0.2));
        lam.layers.push(Layer::new("l1", "45", "mat", 45.0, 0.15));
        lam.layers.push(Layer::new("l2", "-30", "mat", -30.0, 0.1));
        let clt = CltLaminate::new(&lam, &materials_map()).unwrap();

        let contributions = clt.layer_contributions();
        assert_eq!(contributions.len(), 3);
        assert_eq!(
            contributions.iter().map(|c| c.layer_number).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );

        let mut summed_a = vec![vec![0.0; 3]; 3];
        let mut summed_b = vec![vec![0.0; 3]; 3];
        let mut summed_d = vec![vec![0.0; 3]; 3];
        for c in &contributions {
            for m in 0..3 {
                for n in 0..3 {
                    summed_a[m][n] += c.a_contribution[m][n];
                    summed_b[m][n] += c.b_contribution[m][n];
                    summed_d[m][n] += c.d_contribution[m][n];
                }
            }
        }

        for m in 0..3 {
            for n in 0..3 {
                assert!((summed_a[m][n] - clt.a_matrix()[m][n]).abs() < 1e-9);
                assert!((summed_b[m][n] - clt.b_matrix()[m][n]).abs() < 1e-9);
                assert!((summed_d[m][n] - clt.d_matrix()[m][n]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn missing_material_is_an_error_not_a_panic() {
        let mut lam = Laminate::new("id", "lam");
        lam.layers
            .push(Layer::new("l0", "0", "unknown-material", 0.0, 0.2));
        let result = CltLaminate::new(&lam, &materials_map());
        assert_eq!(
            result.unwrap_err(),
            LaminateError::MissingMaterial("unknown-material".to_string())
        );
    }
}
