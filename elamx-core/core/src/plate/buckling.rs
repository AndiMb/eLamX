//! Buckling of a rectangular laminated plate under in-plane loads.
//!
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/
//!            Buckling.java, Mechanical/Plate.java, Mechanical/InplaneLoad.java
//!
//! Ritz method: the out-of-plane displacement is approximated by a product
//! series of the two edge pairs' shape functions,
//!
//!   w(x, y) = sum_i sum_j  a_ij  X_i(x) Y_j(y),
//!
//! which turns the stability problem into the generalised symmetric eigenvalue
//! problem `Kg a = mu K a` over m*n degrees of freedom. The buckling load
//! factor of a mode is `-1/mu`; the critical one is the smallest positive
//! value, and the critical load flow is that factor times the applied one.

use serde::{Deserialize, Serialize};

use super::boundary::{Ansatz, Boundary, BoundaryCondition, Product};
use super::dmatrix::DMatrixKind;
use super::ritz::{assemble, plate_stiffness, surface, transposed, SurfaceScale, Term};
use super::stiffener::{load_terms, stiffness_terms, Stiffener};
use super::system::{shape_rows, PlateError, PlateGeometry, RitzBlocks};
use crate::clt::CltLaminate;
use crate::mathtools::{self, EigenError, SquareMatrix, Vectors};

/// Everything the buckling calculation needs besides the laminate itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BucklingInput {
    /// Plate extent in x, in mm.
    pub length: f64,
    /// Plate extent in y, in mm.
    pub width: f64,
    /// Applied in-plane load flows, in N/mm. Their RATIO is what matters -
    /// the result scales the whole triple by one common factor.
    pub n_x: f64,
    pub n_y: f64,
    pub n_xy: f64,
    /// Edge condition of the two edges normal to x.
    pub bc_x: BoundaryCondition,
    /// Edge condition of the two edges normal to y.
    pub bc_y: BoundaryCondition,
    /// Ritz terms in x and y. m*n is the size of the eigenvalue problem, so
    /// cost grows as (m*n)^3. [`Ansatz`] says how many are sensible.
    pub m: usize,
    pub n: usize,
    /// Which shape functions carry the deflection. Files and requests written
    /// before there was a choice are calculated with the beam modes they were
    /// made for.
    #[serde(default)]
    pub ansatz: Ansatz,
    /// Which bending stiffness matrix the plate is analysed with.
    pub d_matrix: DMatrixKind,
    /// Beam stiffeners glued to the plate.
    ///
    /// Defaulted on deserialisation so that a request or a file written before
    /// stiffeners existed still reads as a plate without any.
    #[serde(default)]
    pub stiffeners: Vec<Stiffener>,
    /// Whether the stiffeners carry their share of the in-plane load. Then the
    /// load flows act on the skin alone and each stiffener is strained with it,
    /// which gives it a force of its own that helps it to buckle. Off, as in
    /// every file written before the choice existed, the stiffeners only
    /// stiffen.
    #[serde(default)]
    pub stiffeners_carry_load: bool,
}

impl BucklingInput {
    pub fn geometry(&self) -> PlateGeometry<'_> {
        PlateGeometry {
            length: self.length,
            width: self.width,
            bc_x: self.bc_x,
            bc_y: self.bc_y,
            ansatz: self.ansatz,
            stiffeners: &self.stiffeners,
            point_loads: &[],
        }
    }
}

impl Default for BucklingInput {
    fn default() -> Self {
        // What a new analysis starts with.
        BucklingInput {
            length: 500.0,
            width: 500.0,
            n_x: 1.0,
            n_y: 0.0,
            n_xy: 0.0,
            bc_x: BoundaryCondition::SimplySimply,
            bc_y: BoundaryCondition::SimplySimply,
            m: Ansatz::Legendre.default_terms(),
            n: Ansatz::Legendre.default_terms(),
            ansatz: Ansatz::Legendre,
            d_matrix: DMatrixKind::Standard,
            stiffeners: Vec::new(),
            stiffeners_carry_load: false,
        }
    }
}

/// One buckling mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BucklingMode {
    /// Load factor: the applied load flows multiplied by this buckle the plate.
    pub eigenvalue: f64,
    /// Modal amplitudes a_ij, m rows of n, matching the Ritz series above.
    /// Unit-normalised as a flat vector, so only the SHAPE is meaningful.
    /// Empty beyond the modes a request asked the shapes of.
    pub shape: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BucklingResult {
    /// Smallest positive load factor, i.e. the critical one. `None` when no
    /// eigenvalue came out positive, which means the plate does not buckle
    /// under this load direction (e.g. pure tension).
    pub critical_factor: Option<f64>,
    /// Critical load flows: `critical_factor` times the applied n_x/n_y/n_xy.
    pub n_crit: Option<[f64; 3]>,
    /// All m*n modes, ordered by ascending |load factor|.
    pub modes: Vec<BucklingMode>,
    /// Set when the chosen D-matrix assumes a symmetric laminate but the
    /// laminate is not - the numbers are still returned, since eLamX2 also
    /// computes them, but they are only as good as that assumption.
    pub symmetry_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BucklingError {
    Plate(PlateError),
    /// No load at all: the geometric stiffness matrix is identically zero and
    /// there is nothing to scale.
    NoLoad,
    /// A load flow that is infinite or not a number.
    LoadNotFinite,
    /// Stiffeners that carry load need the laminate, not only its D matrix.
    NeedsLaminate,
    /// The stiffness matrix was not positive definite.
    Eigen(EigenError),
}

impl std::fmt::Display for BucklingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BucklingError::Plate(e) => write!(f, "{e}"),
            BucklingError::NoLoad => {
                write!(f, "all in-plane load flows are zero - nothing to scale")
            }
            BucklingError::LoadNotFinite => write!(f, "a load flow is not a finite number"),
            BucklingError::NeedsLaminate => {
                write!(f, "stiffeners that carry load need the laminate, not only its D matrix")
            }
            BucklingError::Eigen(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for BucklingError {}

impl From<EigenError> for BucklingError {
    fn from(e: EigenError) -> Self {
        BucklingError::Eigen(e)
    }
}

impl From<PlateError> for BucklingError {
    fn from(e: PlateError) -> Self {
        BucklingError::Plate(e)
    }
}

/// The products of the work the in-plane load flows do. Port of
/// Mechanical/InplaneLoad.java `add`.
fn inplane_load(n_x: f64, n_y: f64, n_xy: f64, bx: &Boundary, by: &Boundary) -> Vec<Term> {
    let mut terms = vec![
        Term { coefficient: n_x, x: bx.integrals(Product::DxDx), y: by.integrals(Product::XX) },
        Term { coefficient: n_y, x: bx.integrals(Product::XX), y: by.integrals(Product::DxDx) },
    ];
    if n_xy != 0.0 {
        let (x, y) = (bx.integrals(Product::XDx), by.integrals(Product::XDx));
        terms.push(Term { coefficient: n_xy, x: transposed(&x, bx.terms()), y: y.clone() });
        terms.push(Term { coefficient: n_xy, x, y: transposed(&y, by.terms()) });
    }
    terms
}

/// A plate under its loads, ready for one laminate after the other: the shape
/// functions, their integrals and what they do under the load depend only on
/// the input. An optimiser asks for thousands of laminates on the same plate.
pub struct BucklingProblem<'a> {
    input: &'a BucklingInput,
    m: usize,
    n: usize,
    bx: Boundary,
    by: Boundary,
    blocks: RitzBlocks,
    /// Work of the load on the skin alone.
    plate_load: SquareMatrix,
}

/// The matrices of `(K + lambda Kg) x = 0`.
pub struct BucklingMatrices {
    pub stiffness: SquareMatrix,
    pub geometric_stiffness: SquareMatrix,
}

/// The first way a plate buckles.
#[derive(Debug, Clone, PartialEq)]
pub struct CriticalMode {
    pub factor: f64,
    /// Amplitudes a_ij, m rows of n, as in [`BucklingMode::shape`].
    pub shape: Vec<Vec<f64>>,
}

impl<'a> BucklingProblem<'a> {
    pub fn new(input: &'a BucklingInput) -> Result<Self, BucklingError> {
        BucklingProblem::with_terms(input, input.m, input.n)
    }

    pub(crate) fn with_terms(input: &'a BucklingInput, m: usize, n: usize) -> Result<Self, BucklingError> {
        let geometry = input.geometry();
        geometry.check(m, n)?;
        if geometry.is_movable() {
            return Err(PlateError::Movable.into());
        }
        let loads = [input.n_x, input.n_y, input.n_xy];
        if !loads.iter().all(|v| v.is_finite()) {
            return Err(BucklingError::LoadNotFinite);
        }
        if loads == [0.0; 3] {
            return Err(BucklingError::NoLoad);
        }
        let (bx, by) = geometry.boundaries(m, n);
        let blocks = RitzBlocks::new(&geometry, &bx, &by);
        let plate_load = assemble(&inplane_load(input.n_x, input.n_y, input.n_xy, &bx, &by), m, n);
        Ok(BucklingProblem { input, m, n, bx, by, blocks, plate_load })
    }

    fn stiffness(&self, d: &[[f64; 3]; 3]) -> SquareMatrix {
        let mut terms = plate_stiffness(d, &self.bx, &self.by);
        terms.extend(stiffness_terms(&self.input.stiffeners, &self.bx, &self.by));
        assemble(&terms, self.m, self.n)
    }

    pub fn matrices(&self, laminate: &CltLaminate) -> BucklingMatrices {
        let stiffness = self.stiffness(&self.input.d_matrix.matrix(laminate));
        let mut geometric_stiffness = self.plate_load.clone();
        if self.input.stiffeners_carry_load && !self.input.stiffeners.is_empty() {
            let i = self.input;
            let strain = mathtools::mat_vec_mult(
                &mathtools::get_inverse(laminate.a_matrix()),
                &[i.n_x, i.n_y, i.n_xy],
            );
            let load = assemble(&load_terms(&i.stiffeners, [strain[0], strain[1]], &self.bx, &self.by), self.m, self.n);
            geometric_stiffness.add(&load);
        }
        BucklingMatrices { stiffness, geometric_stiffness }
    }

    /// Only the critical load factor. Much faster than [`calculate`].
    pub fn critical_factor(&self, laminate: &CltLaminate) -> Result<Option<f64>, BucklingError> {
        Ok(self.critical_mode(laminate)?.map(|mode| mode.factor))
    }

    /// Only the smallest positive load factor with its mode shape, `None` when
    /// the plate cannot buckle under this load. Much faster than [`calculate`].
    pub fn critical_mode(&self, laminate: &CltLaminate) -> Result<Option<CriticalMode>, BucklingError> {
        self.lowest_mode(&self.matrices(laminate))
    }

    /// [`Self::critical_mode`] for a D matrix that need not belong to a
    /// laminate. Not with stiffeners that carry load: their share depends on
    /// the A matrix.
    pub fn critical_mode_for(&self, d: &[[f64; 3]; 3]) -> Result<Option<CriticalMode>, BucklingError> {
        if self.input.stiffeners_carry_load && !self.input.stiffeners.is_empty() {
            return Err(BucklingError::NeedsLaminate);
        }
        self.lowest_mode(&BucklingMatrices {
            stiffness: self.stiffness(d),
            geometric_stiffness: self.plate_load.clone(),
        })
    }

    fn lowest_mode(&self, matrices: &BucklingMatrices) -> Result<Option<CriticalMode>, BucklingError> {
        let mode = self.blocks.smallest_positive_mode(&matrices.geometric_stiffness, &matrices.stiffness)?;
        Ok(mode.map(|(factor, vector)| CriticalMode {
            factor,
            shape: vector.chunks(self.n).map(<[f64]>::to_vec).collect(),
        }))
    }

    /// Whether the plate does not buckle up to `factor` times the load. Several
    /// times faster than [`Self::critical_factor`].
    pub fn withstands(&self, laminate: &CltLaminate, factor: f64) -> Result<bool, BucklingError> {
        if !(factor > 0.0) {
            return Ok(true);
        }
        let matrices = self.matrices(laminate);
        Ok(self.blocks.no_eigenvalue_up_to(factor, &matrices.geometric_stiffness, &matrices.stiffness)?)
    }
}

/// From this share on, a load factor that falls with more terms is no use.
const MAX_CHANGE: f64 = 0.05;

/// How far the critical load factor still moves with better functions. The
/// Ritz method can only overestimate, so this is the part known to be too much.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BucklingAccuracy {
    /// The smallest load factor found with better functions.
    pub refined_factor: f64,
    /// Which functions they were.
    pub ansatz: Ansatz,
    pub m: usize,
    pub n: usize,
    /// How much lower it is than the critical load factor of the input,
    /// relative to that; `None` when the input finds no buckling at all.
    pub change: Option<f64>,
    /// The input's result is no use: more than 5 % lower, or only the better
    /// functions make the plate buckle.
    pub inaccurate: bool,
}

/// Calculates the critical load factor again with twice the terms, and for
/// beam modes with Legendre polynomials as well: with D16 and D26 beam modes
/// converge so slowly that twice as many hardly show it. Both are upper bounds,
/// so the smaller one counts. `None` when neither finds a load factor or the
/// series is as long as it gets.
///
/// `critical_factor`: the result for the input, `None` if it does not buckle.
pub fn accuracy(
    laminate: &CltLaminate,
    input: &BucklingInput,
    critical_factor: Option<f64>,
) -> Option<BucklingAccuracy> {
    let refined = |terms: usize, condition| terms.max((2 * terms).min(input.ansatz.max_terms(condition)));
    let (m, n) = (refined(input.m, input.bc_x), refined(input.n, input.bc_y));
    let mut best: Option<BucklingAccuracy> = None;
    let mut refine = |input: &BucklingInput, m: usize, n: usize| {
        // The result stands all the same if this fails, as polynomials do for
        // a plate that can move as a whole. Only its accuracy stays open.
        let factor = BucklingProblem::with_terms(input, m, n).and_then(|p| p.critical_factor(laminate));
        let Ok(Some(refined_factor)) = factor else { return };
        if best.is_none_or(|b| refined_factor < b.refined_factor) {
            let change = critical_factor.map(|factor| (1.0 - refined_factor / factor).max(0.0));
            let inaccurate = change.is_none_or(|change| change > MAX_CHANGE);
            best = Some(BucklingAccuracy { refined_factor, ansatz: input.ansatz, m, n, change, inaccurate });
        }
    };
    if (m, n) != (input.m, input.n) {
        refine(input, m, n);
    }
    if input.ansatz == Ansatz::Beam {
        let terms = Ansatz::Legendre.default_terms();
        refine(&BucklingInput { ansatz: Ansatz::Legendre, ..input.clone() }, terms, terms);
    }
    best
}

/// Solves the buckling eigenvalue problem for `laminate` under `input`, with
/// the shapes of all modes.
pub fn calculate(laminate: &CltLaminate, input: &BucklingInput) -> Result<BucklingResult, BucklingError> {
    calculate_with_shapes(laminate, input, Vectors::First(usize::MAX))
}

/// As [`calculate`], with only the shapes asked for. All eigenvalues come in
/// any case. With 20 x 20 terms the shapes are 160000 numbers, which take longer
/// to hand over than to calculate.
pub fn calculate_with_shapes(
    laminate: &CltLaminate,
    input: &BucklingInput,
    shapes: Vectors,
) -> Result<BucklingResult, BucklingError> {
    let problem = BucklingProblem::new(input)?;
    let matrices = problem.matrices(laminate);
    let solution = problem.blocks.eigen(&matrices.geometric_stiffness, &matrices.stiffness, shapes)?;

    // Eigenvalues arrive ordered by ascending magnitude, so the first
    // positive one is the critical load factor.
    let critical = solution.eigenvalues.iter().position(|v| *v >= 0.0 && v.is_finite());
    let critical_factor = critical.map(|index| solution.eigenvalues[index]);
    let n_crit = critical_factor.map(|f| [f * input.n_x, f * input.n_y, f * input.n_xy]);

    let modes = solution
        .eigenvalues
        .iter()
        .zip(&solution.eigenvectors)
        .map(|(&eigenvalue, vector)| BucklingMode { eigenvalue, shape: shape_rows(vector, input.n) })
        .collect();

    Ok(BucklingResult {
        critical_factor,
        n_crit,
        modes,
        symmetry_warning: input.d_matrix.needs_symmetric_laminate() && !laminate.is_symmetric(),
    })
}

/// Samples a mode's displacement surface on a `nx_samples` x `ny_samples`
/// grid, normalised so the largest absolute deflection is 1.
///
/// Takes the modal amplitudes rather than a whole `BucklingMode` so a caller
/// that kept only the amplitudes (the web frontend does - the eigenvalue list
/// travels without surfaces, and one gets sampled on demand when the user
/// picks a mode) can ask for a surface without reassembling the mode.
///
/// The amplitudes alone are not plottable: turning them back into w(x, y)
/// needs the shape functions, which live here. Sampling in the core rather
/// than the frontend also keeps the shape-function definitions in exactly one
/// place. The shape must have passed the check of `PlateGeometry`.
pub fn mode_surface(
    shape: &[Vec<f64>],
    input: &BucklingInput,
    nx_samples: usize,
    ny_samples: usize,
) -> Vec<Vec<f64>> {
    let (bx, by) = input.geometry().boundaries(shape.len(), shape[0].len());
    // Normalised: a buckling mode has a shape but no amplitude, so the peak is
    // scaled to 1 and the view exaggerates it from there.
    surface(
        shape,
        input.length,
        input.width,
        &bx,
        &by,
        nx_samples,
        ny_samples,
        SurfaceScale::Normalised,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clt::CltLaminate;
    use crate::model::{Laminate, Layer, Material};
    use std::collections::HashMap;

    /// Isotropic-ish layup whose D matrix is easy to reason about.
    fn isotropic_plate(thickness_per_layer: f64, layers: usize) -> CltLaminate {
        // An isotropic material: E_par = E_nor, G = E/(2(1+nu)).
        let e = 70_000.0;
        let nu = 0.3;
        let material = Material::new("iso", "iso", e, e, nu, e / (2.0 * (1.0 + nu)), 1.6e-9);

        let mut materials = HashMap::new();
        materials.insert("iso".to_string(), material);

        let laminate = Laminate {
            id: "l".into(),
            name: "l".into(),
            layers: (0..layers)
                .map(|i| {
                    Layer::new(
                        format!("y{i}"),
                        format!("y{i}"),
                        "iso",
                        0.0,
                        thickness_per_layer,
                    )
                })
                .collect(),
            symmetric: false,
            with_middle_layer: false,
            invert_z: false,
            offset: 0.0,
        };
        CltLaminate::new(&laminate, &materials).unwrap()
    }

    /// Closed-form buckling of a simply supported isotropic plate under
    /// uniaxial compression: N_crit = k * pi^2 * D / b^2 with
    /// k = (m*b/a + a/(m*b))^2. This is the textbook check the Ritz solution
    /// has to reproduce, and it is independent of the Java implementation.
    #[test]
    fn square_simply_supported_isotropic_plate_matches_closed_form() {
        let t_layer = 0.25;
        let layers = 8;
        let t = t_layer * layers as f64;
        let plate = isotropic_plate(t_layer, layers);

        let e = 70_000.0;
        let nu = 0.3;
        let d_iso = e * t.powi(3) / (12.0 * (1.0 - nu * nu));

        let a = 400.0;
        let b = 400.0;
        let input = BucklingInput {
            length: a,
            width: b,
            // Compression is negative in this sign convention: the load factor
            // has to come out positive for a compressive load.
            n_x: -1.0,
            n_y: 0.0,
            n_xy: 0.0,
            bc_x: BoundaryCondition::SimplySimply,
            bc_y: BoundaryCondition::SimplySimply,
            m: 8,
            n: 8,
            ansatz: Ansatz::Legendre,
            d_matrix: DMatrixKind::Standard,
            stiffeners: Vec::new(),
            stiffeners_carry_load: false,
        };
        let result = calculate(&plate, &input).unwrap();
        let factor = result.critical_factor.expect("plate should buckle");

        // Square plate: k = 4 for the first mode.
        let expected = 4.0 * std::f64::consts::PI.powi(2) * d_iso / (b * b);
        let got = factor; // load flow was 1.0, so factor IS the critical flow
        assert!(
            (got - expected).abs() / expected < 5e-3,
            "critical load {got} vs closed form {expected}"
        );
    }

    #[test]
    fn longer_plate_buckles_into_more_half_waves() {
        // a/b = 2 is the classic case where two half-waves in x beat one, and
        // k returns to 4. Same critical load as the square plate.
        let t_layer = 0.25;
        let layers = 8;
        let t = t_layer * layers as f64;
        let plate = isotropic_plate(t_layer, layers);
        let d_iso = 70_000.0 * t.powi(3) / (12.0 * (1.0 - 0.3 * 0.3));

        let b = 300.0;
        let input = BucklingInput {
            length: 2.0 * b,
            width: b,
            n_x: -1.0,
            n_y: 0.0,
            n_xy: 0.0,
            bc_x: BoundaryCondition::SimplySimply,
            bc_y: BoundaryCondition::SimplySimply,
            m: 8,
            n: 8,
            ansatz: Ansatz::Legendre,
            d_matrix: DMatrixKind::Standard,
            stiffeners: Vec::new(),
            stiffeners_carry_load: false,
        };
        let factor = calculate(&plate, &input).unwrap().critical_factor.unwrap();
        let expected = 4.0 * std::f64::consts::PI.powi(2) * d_iso / (b * b);
        assert!(
            (factor - expected).abs() / expected < 5e-3,
            "{factor} vs {expected}"
        );
    }

    #[test]
    fn clamped_edges_carry_more_load_than_simply_supported() {
        let plate = isotropic_plate(0.25, 8);
        let base = BucklingInput {
            length: 400.0,
            width: 400.0,
            n_x: -1.0,
            m: 8,
            n: 8,
            ..Default::default()
        };
        let ss = calculate(&plate, &base).unwrap().critical_factor.unwrap();
        let clamped = calculate(
            &plate,
            &BucklingInput {
                bc_x: BoundaryCondition::ClampedClamped,
                bc_y: BoundaryCondition::ClampedClamped,
                ..base.clone()
            },
        )
        .unwrap()
        .critical_factor
        .unwrap();
        assert!(
            clamped > ss * 2.0,
            "clamped {clamped} should be far above simply supported {ss}"
        );
    }

    #[test]
    fn tension_does_not_buckle_the_plate() {
        // Pure tension: every eigenvalue that would scale it into buckling is
        // negative, so there is no positive critical factor.
        let plate = isotropic_plate(0.25, 8);
        let result = calculate(
            &plate,
            &BucklingInput {
                length: 400.0,
                width: 400.0,
                n_x: 1.0,
                m: 6,
                n: 6,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            result.critical_factor.is_none() || result.critical_factor.unwrap() > 1e6,
            "tension gave critical factor {:?}",
            result.critical_factor
        );
    }

    #[test]
    fn load_factor_scales_inversely_with_applied_load() {
        let plate = isotropic_plate(0.25, 8);
        let base = BucklingInput {
            length: 400.0,
            width: 400.0,
            n_x: -1.0,
            m: 6,
            n: 6,
            ..Default::default()
        };
        let f1 = calculate(&plate, &base).unwrap().critical_factor.unwrap();
        let f2 = calculate(&plate, &BucklingInput { n_x: -2.0, ..base.clone() })
            .unwrap()
            .critical_factor
            .unwrap();
        assert!((f1 / f2 - 2.0).abs() < 1e-6, "{f1} vs {f2}");
    }

    #[test]
    fn refining_the_ritz_series_converges_from_above() {
        // More terms can only lower the computed load - the Ritz method is an
        // upper bound on the true buckling load.
        let plate = isotropic_plate(0.25, 8);
        let base = BucklingInput {
            length: 500.0,
            width: 300.0,
            n_x: -1.0,
            bc_x: BoundaryCondition::ClampedClamped,
            bc_y: BoundaryCondition::SimplySimply,
            ..Default::default()
        };
        let coarse = calculate(&plate, &BucklingInput { m: 4, n: 4, ..base.clone() })
            .unwrap()
            .critical_factor
            .unwrap();
        let fine = calculate(&plate, &BucklingInput { m: 10, n: 10, ..base.clone() })
            .unwrap()
            .critical_factor
            .unwrap();
        assert!(fine <= coarse * (1.0 + 1e-9), "fine {fine} exceeded coarse {coarse}");
        assert!((fine - coarse).abs() / fine < 0.1, "suspiciously far apart");
    }

    #[test]
    fn rejects_degenerate_input() {
        let plate = isotropic_plate(0.25, 8);
        assert!(matches!(
            calculate(&plate, &BucklingInput { m: 0, ..Default::default() }),
            Err(BucklingError::Plate(PlateError::TermCountOutOfRange { .. }))
        ));
        assert!(matches!(
            calculate(&plate, &BucklingInput { m: 41, ..Default::default() }),
            Err(BucklingError::Plate(PlateError::TermCountOutOfRange { .. }))
        ));
        assert!(matches!(
            calculate(&plate, &BucklingInput { length: 0.0, ..Default::default() }),
            Err(BucklingError::Plate(PlateError::NonPositiveDimensions { .. }))
        ));
        assert!(matches!(
            calculate(
                &plate,
                &BucklingInput { n_x: 0.0, n_y: 0.0, n_xy: 0.0, ..Default::default() }
            ),
            Err(BucklingError::NoLoad)
        ));
    }

    #[test]
    fn mode_surface_respects_the_edge_conditions() {
        let plate = isotropic_plate(0.25, 8);
        let input = BucklingInput {
            length: 400.0,
            width: 400.0,
            n_x: -1.0,
            m: 6,
            n: 6,
            ..Default::default()
        };
        let result = calculate(&plate, &input).unwrap();
        let critical = result
            .modes
            .iter()
            .find(|m| m.eigenvalue >= 0.0)
            .expect("a positive mode");
        let surface = mode_surface(&critical.shape, &input, 21, 21);

        assert_eq!(surface.len(), 21);
        assert_eq!(surface[0].len(), 21);
        // Simply supported all round: zero deflection along every edge.
        // The index walks a row AND a column here, so `enumerate()` over one of
        // them would not remove it.
        #[allow(clippy::needless_range_loop)]
        for s in 0..21 {
            assert!(surface[0][s].abs() < 1e-6, "top edge at {s}");
            assert!(surface[20][s].abs() < 1e-6, "bottom edge at {s}");
            assert!(surface[s][0].abs() < 1e-6, "left edge at {s}");
            assert!(surface[s][20].abs() < 1e-6, "right edge at {s}");
        }
        // Normalised to a peak of exactly 1, and the first mode has a single
        // bulge, so the centre is where that peak sits.
        assert!((surface[10][10].abs() - 1.0).abs() < 1e-6);
    }
}
