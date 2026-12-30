//! Finite element kernel for sandwich panels.
//!
//! Layered solid elements with 20 nodes - one layer of elements per face, the
//! core in several - solved for a static load and for linear buckling. It knows
//! numbers only: no laminates, no strengths, no text. What to calculate and
//! what the result means is `elamx_core::sandwich`.
//!
//! Reference: eLamX2/Sandwich/kernel/src/{element,model,solver}.rs. Element,
//! mesh, supports and the Lanczos iteration are the same there; what differs is
//! how the equations are solved. The Java version hands them to a general
//! library on all processor cores. In a browser there is one thread and little
//! memory, so this kernel assembles straight into its own factor (see
//! [`factor`]) and never holds the stiffness matrix beside it.

pub mod element;
pub mod factor;
mod lanczos;
pub mod model;

pub use element::{Material, Ply};
pub use model::{solve, Edge, Input, Output, Pressure, Raw};

/// Why there is no solution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The numbers describe no possible model.
    Input,
    /// The supports do not hold the plate, or the stiffnesses are too far apart.
    Singular,
    Cancelled,
    /// No buckling factor was found.
    NotConverged,
    /// The model needs more memory than there is, or than is reasonable.
    Memory,
}

/// What the kernel is working on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Building and factorising the equations.
    Factor,
    /// Iterating for the buckling factors.
    Buckling,
}

/// Called with the stage and how much of it is done, 0 to 1. Returns whether to
/// go on; `false` ends the calculation with [`Error::Cancelled`].
pub type Progress<'a> = dyn FnMut(Stage, f64) -> bool + 'a;
