//! Material/Layer/Laminate data model. Reference: eLamX2/Laminate/src/de/elamx/laminate/{Laminat,DataLayer,DefaultMaterial}.java

pub mod laminate;
pub mod layer;
pub mod material;
pub mod stress_strain_state;

pub use laminate::{Laminate, ResolvedLayer};
pub use layer::{is_level, Layer, MAX_LEVEL};
pub use material::{Material, StrengthOrigin, R13, R23, R33T};
pub use stress_strain_state::StressStrainState;
