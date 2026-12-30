//! Thin-walled profile of symmetric laminates: stiffnesses, wall forces, column
//! and local buckling, and the values to use it as a stiffener of a plate.
//! Reference: eLamX2/Profile/src/de/elamx/profile/
//!
//! After L. P. Kollar, G. S. Springer: *Mechanics of Composite Structures*,
//! Cambridge University Press 2003, chapter 6. Dimensions at the center lines.
//! y points right, z up; the origin is at half the web height, for C and L in
//! the center line of the web.

use super::local_buckling::{both_edges_orthotropic, one_edge, one_edge_orthotropic, Strip};
use super::{allowed, check_laminate, first_ply_factor, positive, DetailError, DetailNote};
use crate::clt::{CltLaminate, Loads};
use crate::failure::CriterionRegistry;
use crate::model::Material;
use crate::plate::{Stiffener, StiffenerDirection, StiffenerGeometry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum ProfileShape {
    I,
    /// Both flanges point to the right.
    C,
    /// The flange is at the bottom.
    T,
    /// The flange is at the bottom and points to the right.
    L,
    /// Two upright webs, the crown on top, two feet at the bottom pointing
    /// outwards.
    Hat,
    Box,
    /// Only one web.
    Rect,
}

impl ProfileShape {
    pub const ALL: [ProfileShape; 7] =
        [ProfileShape::I, ProfileShape::C, ProfileShape::T, ProfileShape::L, ProfileShape::Hat, ProfileShape::Box, ProfileShape::Rect];

    /// The name in the project file.
    pub fn code(self) -> &'static str {
        match self {
            ProfileShape::I => "i",
            ProfileShape::C => "c",
            ProfileShape::T => "t",
            ProfileShape::L => "l",
            ProfileShape::Hat => "hat",
            ProfileShape::Box => "box",
            ProfileShape::Rect => "rect",
        }
    }

    pub fn has_flanges(self) -> bool {
        self != ProfileShape::Rect
    }

    pub fn is_closed(self) -> bool {
        self == ProfileShape::Box
    }

    /// The walls. Flanges of I and T are two halves, because each buckles by
    /// itself.
    fn walls(self, height: f64, top: f64, bottom: f64) -> Vec<Wall> {
        use Support::{BothEdges, None, OneEdge};
        use WallPart::*;
        let (h, t, b) = (height / 2.0, top / 2.0, bottom / 2.0);
        let wall = |part, y1, z1, y2, z2, support| Wall { part, y1, z1, y2, z2, support };
        match self {
            ProfileShape::I => vec![
                wall(TopLeft, 0.0, h, -t, h, OneEdge),
                wall(TopRight, 0.0, h, t, h, OneEdge),
                wall(Web, 0.0, -h, 0.0, h, BothEdges),
                wall(BottomLeft, 0.0, -h, -b, -h, OneEdge),
                wall(BottomRight, 0.0, -h, b, -h, OneEdge),
            ],
            ProfileShape::C => vec![
                wall(Top, 0.0, h, top, h, OneEdge),
                wall(Web, 0.0, -h, 0.0, h, BothEdges),
                wall(Bottom, 0.0, -h, bottom, -h, OneEdge),
            ],
            ProfileShape::T => vec![
                wall(Web, 0.0, -h, 0.0, h, OneEdge),
                wall(BottomLeft, 0.0, -h, -b, -h, OneEdge),
                wall(BottomRight, 0.0, -h, b, -h, OneEdge),
            ],
            ProfileShape::L => vec![wall(Web, 0.0, -h, 0.0, h, OneEdge), wall(Bottom, 0.0, -h, bottom, -h, OneEdge)],
            ProfileShape::Hat => vec![
                wall(Top, -t, h, t, h, BothEdges),
                wall(WebLeft, -t, -h, -t, h, BothEdges),
                wall(WebRight, t, -h, t, h, BothEdges),
                wall(BottomLeft, -t, -h, -t - bottom, -h, OneEdge),
                wall(BottomRight, t, -h, t + bottom, -h, OneEdge),
            ],
            ProfileShape::Box => vec![
                wall(Top, -t, h, t, h, BothEdges),
                wall(WebLeft, -t, -h, -t, h, BothEdges),
                wall(WebRight, t, -h, t, h, BothEdges),
                wall(Bottom, -t, -h, t, -h, BothEdges),
            ],
            ProfileShape::Rect => vec![wall(Web, 0.0, -h, 0.0, h, None)],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum WallPart {
    Top,
    TopLeft,
    TopRight,
    Web,
    WebLeft,
    WebRight,
    Bottom,
    BottomLeft,
    BottomRight,
}

impl WallPart {
    pub fn code(self) -> &'static str {
        match self {
            WallPart::Top => "top",
            WallPart::TopLeft => "top_left",
            WallPart::TopRight => "top_right",
            WallPart::Web => "web",
            WallPart::WebLeft => "web_left",
            WallPart::WebRight => "web_right",
            WallPart::Bottom => "bottom",
            WallPart::BottomLeft => "bottom_left",
            WallPart::BottomRight => "bottom_right",
        }
    }

    /// Whether it is made of the laminate of the flanges.
    pub fn is_flange(self) -> bool {
        !matches!(self, WallPart::Web | WallPart::WebLeft | WallPart::WebRight)
    }
}

/// Long edges held by other walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Support {
    BothEdges,
    OneEdge,
    None,
}

/// A straight wall between two points of its center line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Wall {
    pub part: WallPart,
    pub y1: f64,
    pub z1: f64,
    pub y2: f64,
    pub z2: f64,
    pub support: Support,
}

impl Wall {
    fn width(&self) -> f64 {
        (self.y2 - self.y1).hypot(self.z2 - self.z1)
    }

    fn cos(&self) -> f64 {
        (self.y2 - self.y1) / self.width()
    }

    fn sin(&self) -> f64 {
        (self.z2 - self.z1) / self.width()
    }
}

/// Lengths in mm, forces in N, moments in Nmm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ProfileInput {
    pub shape: ProfileShape,
    /// Between the center lines of the flanges.
    pub web_height: f64,
    /// Top flange; of a hat the crown, of a box the width.
    pub flange_width_top: f64,
    /// Bottom flange; of a hat each of the two feet.
    pub flange_width_bottom: f64,
    pub length: f64,
    /// Factor C of the column buckling load.
    pub fixity: f64,
    /// Tension positive.
    pub force_n: f64,
    /// About the y axis, positive with tension on top.
    pub moment_y: f64,
    /// About the z axis, positive with tension on the side of positive y.
    pub moment_z: f64,
    pub torque: f64,
    /// UUID of the laminate of the flanges, `None` for the one of the web.
    pub flange: Option<String>,
}

impl Default for ProfileInput {
    fn default() -> Self {
        ProfileInput {
            shape: ProfileShape::I,
            web_height: 50.0,
            flange_width_top: 30.0,
            flange_width_bottom: 30.0,
            length: 500.0,
            fixity: 1.0,
            force_n: 0.0,
            moment_y: 0.0,
            moment_z: 0.0,
            torque: 0.0,
            flange: None,
        }
    }
}

impl ProfileInput {
    /// The laminate of the flanges, if there are any and it is another one.
    pub fn flange_uuid(&self) -> Option<&str> {
        self.flange.as_deref().filter(|_| self.shape.has_flanges())
    }

    /// The first value that is not admissible by itself.
    pub fn check_values(&self) -> Result<(), DetailError> {
        positive("web_height", self.web_height)?;
        positive("flange_width_top", self.flange_width_top)?;
        positive("flange_width_bottom", self.flange_width_bottom)?;
        positive("length", self.length)?;
        positive("fixity", self.fixity)?;
        allowed("force_n", self.force_n, true)?;
        allowed("moment_y", self.moment_y, true)?;
        allowed("moment_z", self.moment_z, true)?;
        allowed("torque", self.torque, true)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct WallResult {
    pub part: WallPart,
    /// The ends of its center line and its thickness, in mm.
    pub y1: f64,
    pub z1: f64,
    pub y2: f64,
    pub z2: f64,
    pub thickness: f64,
    /// Force per width along the profile at the two ends, in N/mm.
    pub n1: f64,
    pub n2: f64,
    /// Shear flow in N/mm, only in closed profiles.
    pub shear: f64,
    /// Compression per width at which it buckles; `None` where the wall does
    /// not buckle by itself.
    pub buckling_load: Option<f64>,
    /// `None` without compression.
    pub buckling_reserve: Option<f64>,
    /// The smallest reserve factor of its plies; `None` without a load, or when
    /// it cannot be judged.
    pub strength_reserve: Option<f64>,
    /// Strengths of its material are missing.
    pub strength_missing: bool,
}

/// Which check has the smallest reserve factor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "check", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum CriticalProfile {
    Column { reserve_factor: f64 },
    LocalBuckling { part: WallPart, reserve_factor: f64 },
    Strength { part: WallPart, reserve_factor: f64 },
}

impl CriticalProfile {
    pub fn reserve_factor(&self) -> f64 {
        match self {
            CriticalProfile::Column { reserve_factor }
            | CriticalProfile::LocalBuckling { reserve_factor, .. }
            | CriticalProfile::Strength { reserve_factor, .. } => *reserve_factor,
        }
    }
}

/// The profile as a stiffener of a plate, which calculates with E I, G J and
/// E A.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct StiffenerSection {
    /// In MPa.
    pub e: f64,
    pub g: f64,
    /// In mm^2.
    pub a: f64,
    /// Second moment of area about its own center of gravity, in mm^4.
    pub i_own: f64,
    /// In mm^4.
    pub j: f64,
    /// In t/mm^3.
    pub rho: f64,
    /// Distance of the center of gravity from the lower and the upper side, in
    /// mm.
    pub lower: f64,
    pub upper: f64,
}

/// Which side of the profile lies on the plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum ProfileSide {
    Lower,
    Upper,
}

impl StiffenerSection {
    /// Second moment of area about the side on the plate, as the other
    /// stiffeners have it: the plate itself uses no lever arm.
    pub fn i(&self, side: ProfileSide) -> f64 {
        let distance = match side {
            ProfileSide::Lower => self.lower,
            ProfileSide::Upper => self.upper,
        };
        self.i_own + self.a * distance * distance
    }

    /// An ordinary stiffener with these values. `position` is the distance from
    /// the middle of the plate, `extent` the size of the plate in the direction
    /// it is measured in: the width for a stiffener along x.
    pub fn to_stiffener(
        &self,
        name: &str,
        direction: StiffenerDirection,
        position: f64,
        side: ProfileSide,
        extent: f64,
    ) -> Result<Stiffener, DetailError> {
        let limit = positive("extent", extent)? / 2.0;
        if !(position.abs() <= limit) {
            return Err(DetailError::OutsidePlate { limit });
        }
        for (field, value) in [("e", self.e), ("a", self.a), ("i", self.i(side))] {
            positive(field, value)?;
        }
        Ok(Stiffener {
            name: name.to_string(),
            direction,
            position,
            geometry: StiffenerGeometry::Direct { e: self.e, i: self.i(side), g: self.g, j: self.j, a: self.a, rho: self.rho },
        })
    }
}

/// Stiffnesses in N and Nmm^2.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct ProfileResult {
    pub ea: f64,
    /// Center of gravity.
    pub y: f64,
    pub z: f64,
    pub ei_y: f64,
    pub ei_z: f64,
    pub ei_yz: f64,
    /// The smaller principal stiffness, which decides about column buckling.
    pub ei_min: f64,
    pub gj: f64,
    /// Mass per length, in t/mm.
    pub mass: f64,
    /// Column buckling load, in N.
    pub column_load: f64,
    pub walls: Vec<WallResult>,
    /// `None` without a compressive force.
    pub column_reserve: Option<f64>,
    /// `None` without any reserve factor.
    pub critical: Option<CriticalProfile>,
    pub stiffener: StiffenerSection,
    pub notes: Vec<DetailNote>,
    #[serde(skip)]
    pub(super) steps: Vec<WallStep>,
}

/// What the raw data show of each wall on the way: its compliances along the
/// profile and the buckling load without D16 and D26.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WallStep {
    pub a11: f64,
    pub a66: f64,
    pub d11: f64,
    pub d66: f64,
    pub orthotropic: Option<f64>,
}

struct Section<'a> {
    wall: Wall,
    laminate: &'a CltLaminate,
    a11: f64,
    a66: f64,
    d11: f64,
    d66: f64,
}

/// Height of the outermost surface at the bottom (-1) or on top (1).
fn side(sections: &[Section], sign: f64) -> f64 {
    let surfaces = sections.iter().map(|s| {
        let half = 0.5 * s.laminate.tges() * s.wall.cos().abs();
        (sign * s.wall.z1).max(sign * s.wall.z2) + half
    });
    sign * surfaces.fold(f64::NEG_INFINITY, f64::max)
}

/// `web` is the laminate of the webs, its x along the profile; `flange` the one
/// of the flanges, `None` for the same one.
pub fn calculate(
    web: &CltLaminate,
    flange: Option<&CltLaminate>,
    input: &ProfileInput,
    materials: &HashMap<String, Material>,
    criteria: &CriterionRegistry,
) -> Result<ProfileResult, DetailError> {
    let shape = input.shape;
    check_laminate(web)?;
    input.check_values()?;
    let flange = match (flange, input.flange_uuid()) {
        (Some(flange), _) => flange,
        (None, None) => web,
        (None, Some(uuid)) => return Err(DetailError::MissingLaminate { uuid: uuid.to_string() }),
    };
    if shape.has_flanges() {
        check_laminate(flange)?;
    }
    if !web.is_symmetric() || shape.has_flanges() && !flange.is_symmetric() {
        return Err(DetailError::Unsymmetric);
    }
    let sections: Vec<Section> = shape
        .walls(input.web_height, input.flange_width_top, input.flange_width_bottom)
        .into_iter()
        .map(|wall| {
            let laminate = if wall.part.is_flange() { flange } else { web };
            let c = laminate.abd_inv_matrix();
            Section { wall, laminate, a11: c[0][0], a66: c[2][2], d11: c[3][3], d66: c[5][5] }
        })
        .collect();

    let (mut ea, mut sy, mut sz, mut area, mut mass) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for s in &sections {
        let b = s.wall.width();
        ea += b / s.a11;
        sy += b / s.a11 * 0.5 * (s.wall.y1 + s.wall.y2);
        sz += b / s.a11 * 0.5 * (s.wall.z1 + s.wall.z2);
        area += b * s.laminate.tges();
        mass += b * s.laminate.area_weight();
    }
    let (ys, zs) = (sy / ea, sz / ea);

    let (mut ei_y, mut ei_z, mut ei_yz) = (0.0, 0.0, 0.0);
    let (mut open_gj, mut open_j) = (0.0, 0.0);
    let (mut closed_flexibility, mut closed_length) = (0.0, 0.0);
    for s in &sections {
        let (b, cos, sin, t) = (s.wall.width(), s.wall.cos(), s.wall.sin(), s.laminate.tges());
        let y = 0.5 * (s.wall.y1 + s.wall.y2) - ys;
        let z = 0.5 * (s.wall.z1 + s.wall.z2) - zs;
        // Along the wall, and bending of the wall itself.
        let along = b * b * b / 12.0 / s.a11;
        let through = b / s.d11;
        ei_y += b * z * z / s.a11 + along * sin * sin + through * cos * cos;
        ei_z += b * y * y / s.a11 + along * cos * cos + through * sin * sin;
        ei_yz += b * y * z / s.a11 + (along - through) * sin * cos;
        open_gj += 4.0 * b / s.d66;
        open_j += b * t * t * t / 3.0;
        closed_flexibility += b * s.a66;
        closed_length += b / t;
    }
    let enclosed = input.web_height * input.flange_width_top;
    let (gj, j) = if shape.is_closed() {
        (4.0 * enclosed * enclosed / closed_flexibility, 4.0 * enclosed * enclosed / closed_length)
    } else {
        (open_gj, open_j)
    };
    let ei_min = 0.5 * (ei_y + ei_z) - (0.5 * (ei_y - ei_z)).hypot(ei_yz);
    let length = input.length;
    let column_load = PI * PI * ei_min * input.fixity / (length * length);
    if [ea, ei_y, ei_z, gj, column_load].iter().any(|value| !value.is_finite() || *value <= 0.0) {
        return Err(DetailError::Stiffness);
    }

    let ProfileInput { force_n: force, moment_y, moment_z, torque, .. } = *input;
    let loaded = [force, moment_y, moment_z, torque].iter().any(|load| *load != 0.0);
    let strain = force / ea;
    let det = ei_y * ei_z - ei_yz * ei_yz;
    let kappa_y = (moment_y * ei_z - moment_z * ei_yz) / det;
    let kappa_z = (moment_z * ei_y - moment_y * ei_yz) / det;
    let shear = if shape.is_closed() { torque / (2.0 * enclosed) } else { 0.0 };

    let strip = Strip::new();
    let mut walls = Vec::with_capacity(sections.len());
    let mut steps = Vec::with_capacity(sections.len());
    for s in &sections {
        let wall = &s.wall;
        let b = wall.width();
        let force_at = |y: f64, z: f64| (strain + kappa_y * (z - zs) + kappa_z * (y - ys)) / s.a11;
        let (n1, n2) = (force_at(wall.y1, wall.z1), force_at(wall.y2, wall.z2));
        let bending = (kappa_y * wall.cos() - kappa_z * wall.sin()) / s.d11;
        let twisting = if shape.is_closed() { 0.0 } else { 2.0 * torque / (gj * s.d66) };

        let d = s.laminate.d_matrix();
        let (buckling_load, orthotropic) = match wall.support {
            Support::BothEdges => (Some(strip.buckling_load(d, b)), Some(both_edges_orthotropic(d, b))),
            Support::OneEdge => (Some(one_edge(s.laminate, b, length)), Some(one_edge_orthotropic(d, b, length))),
            Support::None => (None, None),
        };
        if buckling_load.is_some_and(|load| !load.is_finite()) || !n1.is_finite() || !n2.is_finite() {
            return Err(DetailError::Stiffness);
        }
        let compression = -n1.min(n2);
        let scale = force.abs() / b + (moment_y.abs() + moment_z.abs()) / (b * b);
        // Rounding errors at the neutral point are no compression.
        let buckling_reserve = buckling_load.filter(|_| compression > 1.0e-12 * scale).map(|load| load / compression);

        let mut strength = f64::INFINITY;
        if loaded {
            // The sign of the shear in a wall depends on where one looks from;
            // the worse one counts.
            let signs: &[f64] = if torque == 0.0 { &[1.0] } else { &[1.0, -1.0] };
            for n_x in [n1, n2] {
                for sign in signs {
                    let loads = Loads { n_x, n_xy: sign * shear, m_x: bending, m_xy: sign * twisting, ..Default::default() };
                    let factor = first_ply_factor(s.laminate, loads, materials, criteria)?;
                    if factor.is_nan() || factor < strength {
                        strength = factor;
                    }
                    if factor.is_nan() {
                        break;
                    }
                }
                if strength.is_nan() {
                    break;
                }
            }
        }
        walls.push(WallResult {
            part: wall.part,
            y1: wall.y1,
            z1: wall.z1,
            y2: wall.y2,
            z2: wall.z2,
            thickness: s.laminate.tges(),
            n1,
            n2,
            shear,
            buckling_load,
            buckling_reserve,
            strength_reserve: strength.is_finite().then_some(strength),
            strength_missing: strength.is_nan(),
        });
        steps.push(WallStep { a11: s.a11, a66: s.a66, d11: s.d11, d66: s.d66, orthotropic });
    }

    let e = ea / area;
    let stiffener = StiffenerSection {
        e,
        g: gj / j,
        a: area,
        i_own: ei_y / e,
        j,
        rho: mass / area,
        lower: zs - side(&sections, -1.0),
        upper: side(&sections, 1.0) - zs,
    };

    let mut notes = Vec::new();
    if walls.iter().any(|wall| wall.strength_missing) {
        notes.push(DetailNote::MissingStrength);
    }
    if sections.iter().any(|s| s.wall.width() < 5.0 * s.laminate.tges()) {
        notes.push(DetailNote::ThickWall);
    }
    if force < 0.0 && matches!(shape, ProfileShape::C | ProfileShape::L | ProfileShape::T) {
        notes.push(DetailNote::FlexuralTorsional);
    }
    if force < 0.0 && (moment_y != 0.0 || moment_z != 0.0) {
        notes.push(DetailNote::BeamColumn);
    }
    if torque != 0.0 {
        notes.push(if shape.is_closed() { DetailNote::ShearBuckling } else { DetailNote::Warping });
    }
    let column_reserve = (force < 0.0).then(|| column_load / -force);
    let critical = column_reserve
        .map(|reserve_factor| CriticalProfile::Column { reserve_factor })
        .into_iter()
        .chain(walls.iter().flat_map(|wall| {
            let part = wall.part;
            [
                wall.buckling_reserve.map(|reserve_factor| CriticalProfile::LocalBuckling { part, reserve_factor }),
                wall.strength_reserve.map(|reserve_factor| CriticalProfile::Strength { part, reserve_factor }),
            ]
            .into_iter()
            .flatten()
        }))
        .reduce(|best, next| if next.reserve_factor() < best.reserve_factor() { next } else { best });
    Ok(ProfileResult {
        ea,
        y: ys,
        z: zs,
        ei_y,
        ei_z,
        ei_yz,
        ei_min,
        gj,
        mass,
        column_load,
        walls,
        column_reserve,
        critical,
        stiffener,
        notes,
        steps,
    })
}
