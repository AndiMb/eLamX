//! A single ply within a laminate. Reference: eLamX2/Laminate/src/de/elamx/laminate/{Layer,DataLayer}.java

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A single ply. `angle` is kept private so it can only be set through
/// [`Layer::new`]/[`Layer::set_angle`], which normalize it to -90..=90 degrees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct Layer {
    pub id: String,
    pub name: String,
    // ts-rs prints "failed to parse serde attribute" for this one under
    // `--features ts` and then ignores it, which is the right outcome: the
    // deserializer normalises the angle on the way in, but the wire type is
    // still a plain number and that is what it generates.
    #[serde(deserialize_with = "deserialize_normalized_angle")]
    angle: f64,
    pub thickness: f64,
    pub material_id: String,
    /// Id of the failure criterion assigned to this layer, if any. The failure
    /// criterion registry itself is not ported yet (see the `failure` module) -
    /// the Java original falls back to a default Puck criterion here, which is
    /// deferred until that module exists.
    pub criterion_id: Option<String>,
    /// Further criteria the ply is checked against besides `criterion_id`, in
    /// the user's order. The layer's reserve factor is the minimum over all of
    /// them, a tie going to the one listed first (so `criterion_id` wins ties).
    /// eLamX knows the first of them since 3.3 (`<criterion2>`); the others
    /// travel in the `<webExtension>` of the project file.
    #[serde(default)]
    pub extra_criteria: Vec<String>,
    /// Share of the load at which `criterion_id` has to hold, above 0 and at
    /// most [`MAX_LEVEL`]: the reserve factor at full load is divided by it.
    /// 2/3 for a criterion that need only hold at limit load.
    #[serde(default = "full_load", skip_serializing_if = "is_full_load")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<f64>"))]
    pub criterion_level: f64,
    /// The same for `extra_criteria`, in their order; 1 where the list ends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<Vec<f64>>"))]
    pub extra_levels: Vec<f64>,
}

/// The largest load level of a criterion.
pub const MAX_LEVEL: f64 = 10.0;

pub fn is_level(level: f64) -> bool {
    level > 0.0 && level <= MAX_LEVEL
}

fn full_load() -> f64 {
    1.0
}

fn is_full_load(level: &f64) -> bool {
    *level == 1.0
}

impl Layer {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        material_id: impl Into<String>,
        angle: f64,
        thickness: f64,
    ) -> Self {
        Layer {
            id: id.into(),
            name: name.into(),
            angle: reduce_angle(angle),
            thickness,
            material_id: material_id.into(),
            criterion_id: None,
            extra_criteria: Vec::new(),
            criterion_level: 1.0,
            extra_levels: Vec::new(),
        }
    }

    /// Ply angle in degrees, always normalized to the range -90..=90.
    pub fn angle(&self) -> f64 {
        self.angle
    }

    /// Sets the ply angle, normalizing it to the range -90..=90 (e.g. 100 -> -80).
    pub fn set_angle(&mut self, angle: f64) {
        self.angle = reduce_angle(angle);
    }

    /// Ply angle in radians.
    pub fn rad_angle(&self) -> f64 {
        self.angle.to_radians()
    }

    /// A copy of this layer with a freshly generated id, matching the Java
    /// `DataLayer.getCopy()` semantics.
    pub fn duplicate(&self) -> Layer {
        let mut copy = self.clone();
        copy.id = Uuid::new_v4().to_string();
        copy
    }
}

/// Normalizes an angle in degrees to the range -90..=90, preserving the physical
/// ply orientation (e.g. a 100 degree ply is equivalent to -80 degrees).
fn reduce_angle(angle: f64) -> f64 {
    let sign = angle.signum();
    let mut a = angle.abs() % 180.0;
    if a > 90.0 {
        a -= 180.0;
    }
    sign * a
}

fn deserialize_normalized_angle<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = f64::deserialize(deserializer)?;
    Ok(reduce_angle(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduce_angle_normalizes_to_plus_minus_90() {
        assert_eq!(reduce_angle(45.0), 45.0);
        assert_eq!(reduce_angle(90.0), 90.0);
        assert_eq!(reduce_angle(0.0), 0.0);
        assert_eq!(reduce_angle(100.0), -80.0);
        assert_eq!(reduce_angle(-100.0), 80.0);
        assert_eq!(reduce_angle(200.0), 20.0);
        assert_eq!(reduce_angle(91.0), -89.0);
    }

    #[test]
    fn constructor_and_setter_normalize_angle() {
        let mut l = Layer::new("id", "ply", "mat", 100.0, 0.125);
        assert_eq!(l.angle(), -80.0);
        l.set_angle(91.0);
        assert_eq!(l.angle(), -89.0);
    }

    #[test]
    fn rad_angle_matches_to_radians() {
        let l = Layer::new("id", "ply", "mat", 90.0, 0.125);
        assert!((l.rad_angle() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    }

    #[test]
    fn deserialize_normalizes_out_of_range_angle_from_json() {
        let json = r#"{"id":"id","name":"ply","angle":100.0,"thickness":0.125,"material_id":"mat","criterion_id":null}"#;
        let l: Layer = serde_json::from_str(json).unwrap();
        assert_eq!(l.angle(), -80.0);
    }

    #[test]
    fn duplicate_has_new_id() {
        let l = Layer::new("id", "ply", "mat", 45.0, 0.125);
        let copy = l.duplicate();
        assert_ne!(l.id, copy.id);
        assert_eq!(l.angle(), copy.angle());
        assert_eq!(l.thickness, copy.thickness);
    }
}
