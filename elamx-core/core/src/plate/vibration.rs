//! Free vibration of a rectangular plate.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/Vibration.java
//!
//! The third and last of the Java module's analyses, and the one that needed
//! the least new machinery: the same Ritz stiffness matrix as buckling and
//! deformation, the same stiffeners, the same generalised eigensolver - what
//! is new is a mass matrix in place of the geometric stiffness.
//!
//! Which is also why the sign convention looks odd. The mass matrix has
//! NEGATIVE entries, exactly as the Java does, because the solver
//! both share is written for `(K + lambda B) x = 0`: buckling hands it a
//! geometric stiffness that is already negative under compression, and
//! vibration hands it minus the mass matrix so that the same solver returns
//! `lambda = omega^2` rather than its negative.
//!
//! Units follow from the rest of the crate: mm, N and MPa, with masses in
//! tonnes - so a mass moment is t/mm^2, `lambda` comes out in 1/s^2 and the
//! frequency in Hz with no conversion factor anywhere.

use super::boundary::{Ansatz, Boundary, BoundaryCondition, Product};
use super::dmatrix::DMatrixKind;
use super::ritz::{assemble, plate_stiffness, surface, SurfaceScale, Term};
use super::stiffener::{mass_terms, stiffness_terms, Stiffener};
use super::system::{shape_rows, PlateError, PlateGeometry, RitzBlocks};
use crate::clt::{CltLaminate, MassMoments};
use crate::mathtools::{EigenError, SquareMatrix, Vectors};
use serde::{Deserialize, Serialize};

/// Everything the vibration analysis needs besides the laminate.
///
/// The buckling input without the load flows: a free vibration has no applied
/// load, which is the whole difference between the two analyses at this level.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct VibrationInput {
    /// Plate extent in x, in mm.
    pub length: f64,
    /// Plate extent in y, in mm.
    pub width: f64,
    pub bc_x: BoundaryCondition,
    pub bc_y: BoundaryCondition,
    /// Ritz terms in x and y.
    pub m: usize,
    pub n: usize,
    /// Which shape functions carry the deflection. Files and requests written
    /// before there was a choice are calculated with the beam modes they were
    /// made for.
    #[serde(default)]
    pub ansatz: Ansatz,
    pub d_matrix: DMatrixKind,
    /// Beam stiffeners. Unlike in the other two analyses these carry mass as
    /// well as stiffness, which is the only place a stiffener's area and
    /// density are used at all.
    #[serde(default)]
    pub stiffeners: Vec<Stiffener>,
}

impl VibrationInput {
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

impl Default for VibrationInput {
    fn default() -> Self {
        // What a new analysis starts with.
        VibrationInput {
            length: 500.0,
            width: 500.0,
            bc_x: BoundaryCondition::SimplySimply,
            bc_y: BoundaryCondition::SimplySimply,
            m: Ansatz::Legendre.default_terms(),
            n: Ansatz::Legendre.default_terms(),
            ansatz: Ansatz::Legendre,
            d_matrix: DMatrixKind::Standard,
            stiffeners: Vec::new(),
        }
    }
}

/// One natural vibration mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct VibrationMode {
    /// The eigenvalue itself, omega^2 in 1/s^2. Kept beside the frequency
    /// because it is what the solver returned and what a reader comparing
    /// against another tool will want.
    pub eigenvalue: f64,
    /// Natural frequency in Hz: sqrt(eigenvalue) / (2 pi).
    pub frequency: f64,
    /// Modal amplitudes a_ij, m rows of n. A shape, with no amplitude of its
    /// own - as for a buckling mode. Empty beyond the modes a request asked
    /// the shapes of.
    pub shape: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct VibrationResult {
    /// Lowest natural frequency, in Hz. Zero for a plate that can move as a
    /// whole.
    pub fundamental_frequency: f64,
    /// All m*n modes, by ascending frequency.
    pub modes: Vec<VibrationMode>,
    /// Set when the chosen D matrix assumes a symmetric laminate and this one
    /// is not - the numbers are returned anyway, as eLamX returns them.
    pub symmetry_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VibrationError {
    Plate(PlateError),
    /// Every ply's density is zero. An input someone forgot to fill in, not a
    /// stiff plate.
    MasslessLaminate,
    Eigen(EigenError),
}

impl std::fmt::Display for VibrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VibrationError::Plate(e) => write!(f, "{e}"),
            VibrationError::MasslessLaminate => write!(
                f,
                "the laminate has no mass - every ply's density is zero, so it has no natural frequency"
            ),
            VibrationError::Eigen(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for VibrationError {}

impl From<EigenError> for VibrationError {
    fn from(e: EigenError) -> Self {
        VibrationError::Eigen(e)
    }
}

impl From<PlateError> for VibrationError {
    fn from(e: PlateError) -> Self {
        VibrationError::Plate(e)
    }
}

/// The products of the plate's kinetic energy, with a minus - see the module
/// header. Port of Mechanical/Plate.java `addMass`. `i0` is the mass per area
/// and `i2` its second moment, the rotary inertia.
///
/// An unsymmetric stack also has a first moment, which couples the in-plane
/// inertia to the bending one. This series carries only the deflection, so the
/// coupling is left out, as eLamX leaves it out.
fn plate_mass(moments: &MassMoments, bx: &Boundary, by: &Boundary) -> Vec<Term> {
    let (ixx, idxdx) = (bx.integrals(Product::XX), bx.integrals(Product::DxDx));
    let (jyy, jdydy) = (by.integrals(Product::XX), by.integrals(Product::DxDx));
    vec![
        Term { coefficient: -moments.i0, x: ixx.clone(), y: jyy.clone() },
        Term { coefficient: -moments.i2, x: idxdx, y: jyy },
        Term { coefficient: -moments.i2, x: ixx, y: jdydy },
    ]
}

/// The matrices of `(K + lambda M) x = 0`, M with its negative entries.
pub struct VibrationMatrices {
    pub stiffness: SquareMatrix,
    pub mass: SquareMatrix,
}

/// Stiffness and mass matrix and their split into blocks.
pub fn matrices(
    laminate: &CltLaminate,
    input: &VibrationInput,
) -> Result<(VibrationMatrices, RitzBlocks), VibrationError> {
    let geometry = input.geometry();
    geometry.check(input.m, input.n)?;
    let moments = laminate.mass_moments();
    if !(moments.i0 > 0.0) {
        return Err(VibrationError::MasslessLaminate);
    }
    let (bx, by) = geometry.boundaries(input.m, input.n);
    let mut stiffness = plate_stiffness(&input.d_matrix.matrix(laminate), &bx, &by);
    stiffness.extend(stiffness_terms(&input.stiffeners, &bx, &by));
    let mut mass = plate_mass(&moments, &bx, &by);
    mass.extend(mass_terms(&input.stiffeners, &bx, &by));
    Ok((
        VibrationMatrices {
            stiffness: assemble(&stiffness, input.m, input.n),
            mass: assemble(&mass, input.m, input.n),
        },
        RitzBlocks::new(&geometry, &bx, &by),
    ))
}

/// Solves the free-vibration eigenvalue problem for `laminate` under `input`,
/// with the shapes of all modes.
pub fn calculate(
    laminate: &CltLaminate,
    input: &VibrationInput,
) -> Result<VibrationResult, VibrationError> {
    calculate_with_shapes(laminate, input, Vectors::First(usize::MAX))
}

/// As [`calculate`], with only the shapes asked for.
pub fn calculate_with_shapes(
    laminate: &CltLaminate,
    input: &VibrationInput,
    shapes: Vectors,
) -> Result<VibrationResult, VibrationError> {
    let (matrices, blocks) = matrices(laminate, input)?;
    let solution = blocks.vibration_eigen(&matrices.mass, &matrices.stiffness, shapes)?;

    let modes: Vec<VibrationMode> = solution
        .eigenvalues
        .iter()
        .zip(&solution.eigenvectors)
        .map(|(&eigenvalue, vector)| VibrationMode {
            eigenvalue,
            // A negative eigenvalue has no frequency. The solver orders by
            // magnitude and a well-posed plate gives only positive ones, but
            // a NaN here would travel silently into a table.
            frequency: if eigenvalue >= 0.0 {
                eigenvalue.sqrt() / (2.0 * std::f64::consts::PI)
            } else {
                f64::NAN
            },
            shape: shape_rows(vector, input.n),
        })
        .collect();

    let fundamental_frequency = modes
        .iter()
        .map(|mode| mode.frequency)
        .find(|f| f.is_finite())
        .ok_or(EigenError::NotFinite)?;

    Ok(VibrationResult {
        fundamental_frequency,
        modes,
        symmetry_warning: input.d_matrix.needs_symmetric_laminate() && !laminate.is_symmetric(),
    })
}

/// Samples a mode's displacement surface, normalised to a peak of 1.
///
/// The same call as `buckling::mode_surface`, and for the same reason: a mode
/// has a shape and no amplitude, so the view exaggerates it from a normalised
/// one.
pub fn mode_surface(
    shape: &[Vec<f64>],
    input: &VibrationInput,
    nx_samples: usize,
    ny_samples: usize,
) -> Vec<Vec<f64>> {
    let (bx, by) = input.geometry().boundaries(shape.len(), shape[0].len());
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
    use crate::model::{Laminate, Layer, Material};
    use std::collections::HashMap;

    /// An isotropic-equivalent plate, so the frequencies can be checked
    /// against the closed form.
    fn isotropic_plate(thickness_per_layer: f64, layers: usize, rho: f64) -> CltLaminate {
        let e = 70_000.0;
        let nu = 0.3;
        let material = Material::new("iso", "iso", e, e, nu, e / (2.0 * (1.0 + nu)), rho);
        let mut materials = HashMap::new();
        materials.insert("iso".to_string(), material);

        let mut laminate = Laminate::new("l", "l");
        for i in 0..layers {
            laminate
                .layers
                .push(Layer::new(format!("y{i}"), "", "iso", 0.0, thickness_per_layer));
        }
        CltLaminate::new(&laminate, &materials).unwrap()
    }

    /// Closed-form natural frequencies of a simply supported isotropic plate:
    ///
    /// omega_mn = pi^2 [ (m/a)^2 + (n/b)^2 ] sqrt(D / (rho t))
    ///
    /// This is the textbook check, independent of the Java implementation and
    /// of everything else in this crate. It is thin-plate theory, which drops
    /// the rotary inertia the port keeps, so the agreement is only as good as
    /// that term is small - hence the thin plate below.
    #[test]
    fn simply_supported_isotropic_plate_matches_its_closed_form() {
        let t_layer = 0.125;
        let layers = 8;
        let t = t_layer * layers as f64;
        let rho = 1.6e-9;
        let plate = isotropic_plate(t_layer, layers, rho);

        let (a, b) = (400.0, 300.0);
        let nu = 0.3;
        let d = 70_000.0 * t.powi(3) / (12.0 * (1.0 - nu * nu));

        let input = VibrationInput {
            length: a,
            width: b,
            m: 8,
            n: 8,
            ..Default::default()
        };
        let result = calculate(&plate, &input).unwrap();

        let pi = std::f64::consts::PI;
        let omega = |mm: f64, nn: f64| {
            pi * pi * ((mm / a).powi(2) + (nn / b).powi(2)) * (d / (rho * t)).sqrt()
        };

        // The three lowest half-wave combinations, in the order they come out.
        for (index, (mm, nn)) in [(1.0, 1.0), (2.0, 1.0), (1.0, 2.0)].iter().enumerate() {
            let expected = omega(*mm, *nn) / (2.0 * pi);
            let got = result.modes[index].frequency;
            assert!(
                (got - expected).abs() / expected < 5e-3,
                "mode {index}: {got} Hz vs closed form {expected} Hz"
            );
        }
        assert!((result.fundamental_frequency - result.modes[0].frequency).abs() < 1e-12);
    }

    /// Frequency scales as 1/sqrt(density): a plate of twice the density
    /// vibrates at 1/sqrt(2) of the frequency, with the same mode shapes.
    #[test]
    fn a_heavier_plate_vibrates_more_slowly() {
        let light = isotropic_plate(0.125, 8, 1.6e-9);
        let heavy = isotropic_plate(0.125, 8, 3.2e-9);
        let input = VibrationInput { m: 6, n: 6, ..Default::default() };
        let f_light = calculate(&light, &input).unwrap().fundamental_frequency;
        let f_heavy = calculate(&heavy, &input).unwrap().fundamental_frequency;
        assert!(
            (f_light / f_heavy - 2.0f64.sqrt()).abs() < 1e-6,
            "{f_light} vs {f_heavy}"
        );
    }

    #[test]
    fn clamped_edges_ring_higher_than_simply_supported() {
        let plate = isotropic_plate(0.125, 8, 1.6e-9);
        let base = VibrationInput { m: 8, n: 8, ..Default::default() };
        let simply = calculate(&plate, &base).unwrap().fundamental_frequency;
        let clamped = calculate(
            &plate,
            &VibrationInput {
                bc_x: BoundaryCondition::ClampedClamped,
                bc_y: BoundaryCondition::ClampedClamped,
                ..base.clone()
            },
        )
        .unwrap()
        .fundamental_frequency;
        assert!(clamped > simply * 1.5, "clamped {clamped} vs simply {simply}");
    }

    /// A stiffener raises the frequency: it adds far more stiffness than mass.
    /// The mass term is checked separately below, because a stiffener whose
    /// mass was silently dropped would still pass this.
    #[test]
    fn a_stiffener_raises_the_fundamental_frequency() {
        use crate::plate::{StiffenerDirection, StiffenerGeometry};
        let plate = isotropic_plate(0.125, 8, 1.6e-9);
        let base = VibrationInput { m: 8, n: 8, ..Default::default() };
        let plain = calculate(&plate, &base).unwrap().fundamental_frequency;

        let stiffened = calculate(
            &plate,
            &VibrationInput {
                stiffeners: vec![Stiffener {
                    name: "s".into(),
                    direction: StiffenerDirection::X,
                    position: 0.0,
                    geometry: StiffenerGeometry::IProfile {
                        w1: 20.0,
                        t1: 2.0,
                        e: 70000.0,
                        g: 27000.0,
                        rho: 2.7e-9,
                    },
                }],
                ..base.clone()
            },
        )
        .unwrap()
        .fundamental_frequency;
        assert!(stiffened > plain, "{stiffened} vs {plain}");
    }

    /// The stiffener's own mass, isolated: a stiffener of no stiffness at all
    /// but real density can only slow the plate down.
    #[test]
    fn a_stiffeners_mass_lowers_the_frequency() {
        use crate::plate::{StiffenerDirection, StiffenerGeometry};
        let plate = isotropic_plate(0.125, 8, 1.6e-9);
        let base = VibrationInput { m: 6, n: 6, ..Default::default() };
        let plain = calculate(&plate, &base).unwrap().fundamental_frequency;

        let dead_weight = calculate(
            &plate,
            &VibrationInput {
                stiffeners: vec![Stiffener {
                    name: "ballast".into(),
                    direction: StiffenerDirection::X,
                    position: 0.0,
                    geometry: StiffenerGeometry::Direct {
                        e: 0.0,
                        i: 0.0,
                        g: 0.0,
                        j: 0.0,
                        a: 500.0,
                        rho: 7.85e-9,
                    },
                }],
                ..base.clone()
            },
        )
        .unwrap()
        .fundamental_frequency;
        assert!(dead_weight < plain, "{dead_weight} vs {plain}");
    }

    #[test]
    fn a_laminate_without_density_is_an_error_not_an_infinity() {
        // Still symmetric - a zero density does not make a stack unbalanced.
        let weightless = isotropic_plate(0.125, 8, 0.0);
        assert!(matches!(
            calculate(&weightless, &VibrationInput::default()),
            Err(VibrationError::MasslessLaminate)
        ));
    }

    /// The frequency of an unsymmetric laminate follows from its mass per
    /// area and its bending stiffness. eLamX 3.0 left the mass matrix at zero
    /// and reported infinite frequencies.
    #[test]
    fn an_unsymmetric_laminate_vibrates_too() {
        let material = Material::new("ud", "ud", 140000.0, 10000.0, 0.3, 5000.0, 1.6e-9);
        let mut materials = HashMap::new();
        materials.insert("ud".to_string(), material);
        let mut laminate = Laminate::new("l", "l");
        laminate.layers.push(Layer::new("a", "", "ud", 0.0, 0.2));
        laminate.layers.push(Layer::new("b", "", "ud", 90.0, 0.2));
        let unsymmetric = CltLaminate::new(&laminate, &materials).unwrap();
        assert!(!unsymmetric.is_symmetric());

        let input = VibrationInput { d_matrix: DMatrixKind::DTilde, ..Default::default() };
        let d = DMatrixKind::DTilde.matrix(&unsymmetric);
        let a = input.length;
        // One sine half-wave each way, D16 = D26 = 0; the rotary inertia is
        // negligible for a plate this thin.
        let k = std::f64::consts::PI / a;
        let energy = k.powi(4) * (d[0][0] + 2.0 * (d[0][1] + 2.0 * d[2][2]) + d[1][1]);
        let expected = (energy / (1.6e-9 * 0.4)).sqrt() / (2.0 * std::f64::consts::PI);
        let got = calculate(&unsymmetric, &input).unwrap().fundamental_frequency;
        assert!((got / expected - 1.0).abs() < 1e-5, "{got} vs {expected}");
    }

    /// A free plate has three motions without deformation, frequency zero. The
    /// fourth is the first real one.
    #[test]
    fn a_free_plate_has_three_rigid_motions() {
        let plate = isotropic_plate(0.125, 8, 1.6e-9);
        let input = VibrationInput {
            bc_x: BoundaryCondition::FreeFree,
            bc_y: BoundaryCondition::FreeFree,
            ..Default::default()
        };
        let modes = calculate(&plate, &input).unwrap().modes;
        assert_eq!(modes.iter().take_while(|mode| mode.frequency == 0.0).count(), 3);
        // Leissa, free square plate, nu = 0.3: omega a^2 sqrt(rho h / D) = 13.49
        let d = plate.d_matrix()[0][0];
        let factor = modes[3].eigenvalue.sqrt() * 500.0 * 500.0 * (1.6e-9 / d).sqrt();
        assert!((factor / 13.468 - 1.0).abs() < 5e-3, "{factor}");
    }

    #[test]
    fn rejects_degenerate_input() {
        let plate = isotropic_plate(0.125, 8, 1.6e-9);
        assert!(matches!(
            calculate(&plate, &VibrationInput { m: 0, ..Default::default() }),
            Err(VibrationError::Plate(PlateError::TermCountOutOfRange { .. }))
        ));
        assert!(matches!(
            calculate(&plate, &VibrationInput { length: 0.0, ..Default::default() }),
            Err(VibrationError::Plate(PlateError::NonPositiveDimensions { .. }))
        ));
    }

    #[test]
    fn mode_surface_respects_the_edge_conditions() {
        let plate = isotropic_plate(0.125, 8, 1.6e-9);
        let input = VibrationInput { m: 6, n: 6, ..Default::default() };
        let result = calculate(&plate, &input).unwrap();
        let surface = mode_surface(&result.modes[0].shape, &input, 21, 21);

        #[allow(clippy::needless_range_loop)]
        for s in 0..21 {
            assert!(surface[0][s].abs() < 1e-6, "top edge at {s}");
            assert!(surface[20][s].abs() < 1e-6, "bottom edge at {s}");
            assert!(surface[s][0].abs() < 1e-6, "left edge at {s}");
            assert!(surface[s][20].abs() < 1e-6, "right edge at {s}");
        }
        assert!((surface[10][10].abs() - 1.0).abs() < 1e-6);
    }
}
