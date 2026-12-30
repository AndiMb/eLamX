//! What a sandwich calculation is given.
//! Reference: eLamX2/Sandwich/src/de/elamx/sandwich/{SandwichInput,Quantity,CoreTemplate}.java

use super::SandwichError;
use crate::model::{Laminate, Material};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum SandwichStructure {
    /// Rectangular plate under pressure and loads in its plane.
    Plate,
    /// Bending test on two supports with one or two loads.
    Bending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum SandwichMesh {
    Coarse,
    Medium,
    Fine,
}

impl SandwichMesh {
    /// Elements along the longer side.
    pub(super) fn elements(self) -> usize {
        match self {
            SandwichMesh::Coarse => 12,
            SandwichMesh::Medium => 24,
            SandwichMesh::Fine => 40,
        }
    }

    /// Layers of elements in the core.
    pub(super) fn core_layers(self) -> usize {
        match self {
            SandwichMesh::Coarse => 2,
            SandwichMesh::Medium | SandwichMesh::Fine => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum EdgeSupport {
    Free,
    Simple,
    Clamped,
}

/// Which values a number may take, besides being finite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/", rename = "SandwichRange"))]
pub enum Range {
    Any,
    NotNegative,
    Positive,
}

/// One number of the input: its name - here, in the JSON and in the project
/// file -, where it starts and what it may be.
pub struct SandwichValue {
    pub name: &'static str,
    pub default: f64,
    pub range: Range,
    pub get: fn(&SandwichInput) -> f64,
    pub set: fn(&mut SandwichInput, f64),
}

impl SandwichValue {
    pub fn allows(&self, value: f64) -> bool {
        value.is_finite()
            && match self.range {
                Range::Any => true,
                Range::NotNegative => value >= 0.0,
                Range::Positive => value > 0.0,
            }
    }
}

macro_rules! sandwich_input {
    ($($(#[$doc:meta])* $name:ident: $default:literal $range:ident,)*) => {
        /// Units as everywhere in eLamX: mm, N, MPa, density in t/mm³.
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
        pub struct SandwichInput {
            pub structure: SandwichStructure,
            pub mesh: SandwichMesh,
            /// x = min, x = max, y = min, y = max.
            pub edges: [EdgeSupport; 4],
            $($(#[$doc])* pub $name: f64,)*
        }

        impl Default for SandwichInput {
            fn default() -> Self {
                SandwichInput {
                    structure: SandwichStructure::Plate,
                    mesh: SandwichMesh::Medium,
                    edges: [EdgeSupport::Simple; 4],
                    $($name: $default,)*
                }
            }
        }

        /// The numbers in the order in which eLamX writes them.
        pub const SANDWICH_VALUES: &[SandwichValue] = &[
            $(SandwichValue { name: stringify!($name), default: $default, range: Range::$range, get: |i| i.$name, set: |i, v| i.$name = v },)*
        ];
    };
}

sandwich_input! {
    /// In x direction; the origin is the centre.
    length: 500.0 Positive,
    width: 300.0 Positive,
    core_thickness: 20.0 Positive,
    /// From the x axis to the L direction of the core, degrees.
    core_angle: 0.0 Any,
    /// On the upper side, positive in z direction.
    pressure: 0.01 Any,
    nx: 0.0 Any,
    ny: 0.0 Any,
    nxy: 0.0 Any,
    support_span: 400.0 Positive,
    /// Distance of the two loads, 0 for a single one in the middle.
    load_span: 0.0 NotNegative,
    /// The whole force, positive downwards.
    force: 1000.0 Any,
    pad_width: 10.0 Positive,
    core_el: 70.0 Positive,
    core_ew: 70.0 Positive,
    core_et: 70.0 Positive,
    core_nulw: 0.3 Any,
    core_glw: 20.0 Positive,
    core_glt: 20.0 Positive,
    core_gwt: 20.0 Positive,
    /// Strengths of the core; 0: not given, not checked.
    core_tension: 1.8 NotNegative,
    core_compression: 0.9 NotNegative,
    core_shear_l: 0.76 NotNegative,
    core_shear_w: 0.76 NotNegative,
    core_density: 6.0e-11 NotNegative,
    /// Cell size of a honeycomb, 0 without cells.
    core_cell: 0.0 NotNegative,
}

/// A core with typical values to start from. It does not replace a data sheet.
///
/// The tensile strength of a honeycomb depends on the bond and is therefore
/// missing. In its plane a honeycomb has next to no stiffness.
pub struct CoreTemplate {
    pub id: &'static str,
    pub values: [(&'static str, f64); 13],
}

const fn template(id: &'static str, v: [f64; 12]) -> CoreTemplate {
    CoreTemplate {
        id,
        values: [
            ("core_el", v[0]),
            ("core_ew", v[0]),
            ("core_et", v[1]),
            ("core_nulw", v[2]),
            ("core_glw", v[3]),
            ("core_glt", v[4]),
            ("core_gwt", v[5]),
            ("core_tension", v[6]),
            ("core_compression", v[7]),
            ("core_shear_l", v[8]),
            ("core_shear_w", v[9]),
            ("core_density", v[10]),
            ("core_cell", v[11]),
        ],
    }
}

pub const CORE_TEMPLATES: [CoreTemplate; 3] = [
    // Closed-cell PVC foam, 60 kg/m³
    template("foam", [70.0, 70.0, 0.3, 20.0, 20.0, 20.0, 1.8, 0.9, 0.76, 0.76, 6.0e-11, 0.0]),
    // 4.8 mm cells, 70 kg/m³
    template("aluminium_honeycomb", [0.1, 1000.0, 0.3, 0.1, 470.0, 205.0, 0.0, 3.8, 2.3, 1.5, 7.0e-11, 4.8]),
    // 3.2 mm cells, 48 kg/m³
    template("aramid_honeycomb", [0.1, 138.0, 0.3, 0.1, 44.0, 24.0, 0.0, 2.2, 1.2, 0.69, 4.8e-11, 3.2]),
];

/// Everything a calculation needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct SandwichRequest {
    pub input: SandwichInput,
    /// Upper face; its first ply lies outside.
    pub upper: Laminate,
    /// Lower face, its first ply at the core. `None`: the upper one mirrored.
    #[serde(default)]
    pub lower: Option<Laminate>,
    pub materials: HashMap<String, Material>,
}

impl SandwichInput {
    /// Why these numbers cannot be calculated, before any laminate is looked at.
    pub fn check(&self) -> Result<(), SandwichError> {
        if let Some(value) = SANDWICH_VALUES.iter().find(|v| !v.allows((v.get)(self))) {
            return Err(SandwichError::Value { field: value.name.to_string() });
        }
        if self.structure == SandwichStructure::Plate {
            let supported = self.edges.iter().filter(|e| **e != EdgeSupport::Free).count();
            return if supported >= 2 || self.edges.contains(&EdgeSupport::Clamped) { Ok(()) } else { Err(SandwichError::Support) };
        }
        let (pad, span) = (self.pad_width, self.support_span);
        if span + pad > self.length * (1.0 + 1.0e-9) || span <= pad {
            return Err(SandwichError::Span);
        }
        if self.load_span >= span || (self.load_span > 0.0 && self.load_span < pad) {
            return Err(SandwichError::LoadSpan);
        }
        Ok(())
    }
}
