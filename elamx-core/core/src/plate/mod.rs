//! Rectangular-plate analyses on top of a CLT laminate.
//! Reference: eLamX2/Classical_Laminated_Plate_Theory_Plate/src/de/elamx/clt/plate/
//!
//! All three of the Java module's analyses are here - buckling, deformation
//! and vibration - and they share the Ritz machinery in `ritz` (the stiffness
//! assembly and the evaluation of a coefficient grid into a displacement
//! field) on top of the boundary shape functions and the D-matrix choice.
//! What distinguishes them is only what stands beside that stiffness matrix: a
//! geometric stiffness and an eigenvalue problem, a load vector and a linear
//! solve, or a mass matrix and the same eigenvalue problem. Cutouts are their
//! own problem.
//!
//! Stiffeners live in `stiffener`: an additive contribution to the same
//! stiffness matrix, which is why both analyses carry a list of them and
//! neither had to change anywhere else.

mod beam_tables;
pub mod bound;
pub mod boundary;
/// The integrals as the original tabulated them, kept as a reference for the
/// quadrature.
#[cfg(test)]
mod boundary_tables;
pub mod buckling;
pub mod deformation;
pub mod dmatrix;
pub mod field;
mod legendre;
mod quadrature;
pub mod ritz;
pub mod stiffener;
pub mod system;
pub mod vibration;

pub use boundary::{Ansatz, Boundary, BoundaryCondition, MAX_TERMS};
pub use buckling::{
    accuracy as buckling_accuracy, calculate as calculate_buckling,
    calculate_with_shapes as calculate_buckling_with_shapes, mode_surface, BucklingAccuracy,
    BucklingError, BucklingInput, BucklingMode, BucklingProblem, CriticalMode, BucklingResult,
};
pub use deformation::{
    calculate as calculate_deformation, DeformationError, DeformationInput, DeformationProblem,
    DeformationResult,
    NamedLoad, TransverseLoad,
};
pub use dmatrix::DMatrixKind;
pub use field::{
    evaluate as evaluate_plate_field, PlateField, PlateFieldError, PlateFieldResult,
    PlateFieldSelection, DEFAULT_SAMPLES, MAX_SAMPLES, MIN_SAMPLES,
};
pub use stiffener::{Stiffener, StiffenerDirection, StiffenerGeometry};
pub use system::{PlateError, PlateGeometry, RitzBlocks};
pub use vibration::{
    calculate as calculate_vibration, calculate_with_shapes as calculate_vibration_with_shapes,
    mode_surface as vibration_mode_surface, VibrationError, VibrationInput, VibrationMode, VibrationResult,
};
