//! The bodies a fabric can be draped on.
//! Reference: eLamX2/Draping/src/de/elamx/draping/{Body,Dimension}.java

use super::surface::{Bend, Ellipsoid, Field, Height, Shape, Surface, Tube};
use super::DrapingError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum Body {
    Plane,
    Cylinder,
    Cone,
    Hemisphere,
    Ellipsoid,
    Paraboloid,
    Saddle,
    PipeBend,
    Wave,
    Dome,
    DoubleDome,
}

pub const BODIES: [Body; 11] = [
    Body::Plane,
    Body::Cylinder,
    Body::Cone,
    Body::Hemisphere,
    Body::Ellipsoid,
    Body::Paraboloid,
    Body::Saddle,
    Body::PipeBend,
    Body::Wave,
    Body::Dome,
    Body::DoubleDome,
];

/// A dimension with its limits and where it starts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct BodyParameter {
    pub name: &'static str,
    pub minimum: f64,
    pub maximum: f64,
    pub initial: f64,
    /// Degrees rather than mm.
    pub angle: bool,
}

const fn length(name: &'static str, minimum: f64, maximum: f64, initial: f64) -> BodyParameter {
    BodyParameter { name, minimum, maximum, initial, angle: false }
}

const fn angle(name: &'static str, minimum: f64, maximum: f64, initial: f64) -> BodyParameter {
    BodyParameter { name, minimum, maximum, initial, angle: true }
}

const LENGTH: BodyParameter = length("length", 50.0, 1000.0, 300.0);
const WIDTH: BodyParameter = length("width", 50.0, 1000.0, 300.0);
const TUBE_SECTOR: BodyParameter = angle("sector", 20.0, 300.0, 180.0);
const FILLET: BodyParameter = length("fillet", 5.0, 100.0, 25.0);
const FLANGE: BodyParameter = length("flange", 0.0, 200.0, 40.0);

impl Body {
    pub fn parameters(self) -> &'static [BodyParameter] {
        match self {
            Body::Plane => &const { [LENGTH, WIDTH] },
            Body::Cylinder => &const { [LENGTH, length("radius", 30.0, 500.0, 100.0), TUBE_SECTOR] },
            Body::Cone => &const { [LENGTH, length("radius_start", 10.0, 500.0, 50.0), length("radius_end", 10.0, 500.0, 130.0), TUBE_SECTOR] },
            Body::Hemisphere => &const { [length("radius", 30.0, 500.0, 100.0)] },
            Body::Ellipsoid => {
                &const { [length("semi_axis_x", 30.0, 500.0, 160.0), length("semi_axis_y", 30.0, 500.0, 100.0), length("semi_axis_z", 10.0, 300.0, 70.0)] }
            }
            Body::Paraboloid => &const { [length("radius", 50.0, 500.0, 150.0), length("height", 0.0, 300.0, 80.0)] },
            Body::Saddle => {
                &const { [LENGTH, WIDTH, length("curvature_radius_x", 80.0, 2000.0, 250.0), length("curvature_radius_y", 80.0, 2000.0, 250.0)] }
            }
            Body::PipeBend => {
                &const { [length("axis_radius", 130.0, 600.0, 200.0), length("pipe_radius", 20.0, 100.0, 70.0), angle("sector", 20.0, 180.0, 90.0)] }
            }
            Body::Wave => {
                &const {
                    [
                        LENGTH,
                        WIDTH,
                        length("amplitude", 0.0, 40.0, 12.0),
                        length("wave_length_x", 80.0, 1000.0, 200.0),
                        length("wave_length_y", 80.0, 1000.0, 200.0),
                    ]
                }
            }
            Body::Dome => &const { [length("radius", 30.0, 300.0, 100.0), FILLET, angle("wall_angle", 10.0, 85.0, 70.0), FLANGE] },
            Body::DoubleDome => {
                &const {
                    [
                        length("radius", 30.0, 300.0, 80.0),
                        FILLET,
                        angle("wall_angle", 10.0, 85.0, 60.0),
                        length("distance", 1.0, 500.0, 100.0),
                        length("blend", 5.0, 100.0, 25.0),
                        FLANGE,
                    ]
                }
            }
        }
    }

    pub fn initial_dimensions(self) -> Vec<f64> {
        self.parameters().iter().map(|p| p.initial).collect()
    }

    /// The surface with these dimensions, in the order of [`Body::parameters`].
    pub fn surface(self, v: &[f64]) -> Result<Surface, DrapingError> {
        let parameters = self.parameters();
        if v.len() != parameters.len() {
            return Err(DrapingError::new("dimensions"));
        }
        if let Some((p, _)) = parameters.iter().zip(v).find(|(p, v)| !(p.minimum..=p.maximum).contains(*v)) {
            return Err(DrapingError::new(p.name));
        }
        let rectangle = |height: Height| Field::new(v[0] / 2.0, v[1] / 2.0, false, height);
        let shape: Box<dyn Shape> = match self {
            Body::Plane => Box::new(rectangle(Height::Plane)),
            Body::Cylinder => Box::new(Tube::new(v[0], v[1], v[1], v[2])),
            Body::Cone => Box::new(Tube::new(v[0], v[1], v[2], v[3])),
            Body::Hemisphere => Box::new(Ellipsoid::new(v[0], v[0], v[0], 0.0)),
            Body::Ellipsoid => Box::new(Ellipsoid::new(v[0], v[1], v[2], 0.0)),
            Body::Paraboloid => Box::new(Field::new(v[0], v[0], true, Height::Paraboloid { height: v[1], c: v[1] / (v[0] * v[0]) })),
            Body::Saddle => {
                let cy = 1.0 / v[3];
                Box::new(rectangle(Height::Saddle { cx: 1.0 / v[2], cy, offset: cy * v[1] * v[1] / 8.0 }))
            }
            Body::PipeBend => Box::new(Bend::new(v[0], v[1], v[2])),
            Body::Wave => {
                let k = |wave: f64| 2.0 * std::f64::consts::PI / wave;
                Box::new(rectangle(Height::Wave { amplitude: v[2], kx: k(v[3]), ky: k(v[4]) }))
            }
            Body::Dome => Box::new(Field::dome(v[0], v[1], v[2], 0.0, 0.0, v[3])),
            Body::DoubleDome => Box::new(Field::dome(v[0], v[1], v[2], v[3], v[4], v[5])),
        };
        Ok(Surface::new(shape))
    }
}
