//! The finished net: shear, directions, the flat pattern and the key figures.
//! Reference: eLamX2/Draping/src/de/elamx/draping/DrapedNet.java and, for the
//! colours and the figures, eLamX2/Draping_UI/src/de/elamx/drapingui/
//! {Quantity,KeyFigures}.java

use super::surface::{cross, dot, minus, norm, project, Surface, Vec3};
use super::{DrapingInput, Fabric};
use serde::{Deserialize, Serialize};

/// Smallest share within the body from which a cell counts for the largest values.
const MIN_SHARE: f64 = 0.02;
const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
const NOTHING: u32 = u32::MAX;

/// The nodes: `ni` in warp direction by `nj` in weft direction, those of i = 0
/// first; the start point is (i0, j0).
pub struct Lattice {
    pub ni: usize,
    pub nj: usize,
    pub i0: usize,
    pub j0: usize,
    pub nodes: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub valid: Vec<bool>,
}

impl Lattice {
    pub fn index(&self, i: usize, j: usize) -> usize {
        i * self.nj + j
    }
}

/// What the cells can be coloured by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub enum DrapingQuantity {
    /// Amount of the shear angle.
    Shear,
    /// Warp or fibre against the wanted direction.
    Warp,
    Weft,
}

/// Figures to compare variants by. Angles in degrees.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct DrapingFigures {
    /// Cells wholly or partly on the body.
    pub cells: usize,
    /// Largest and mean amount of the shear angle, the mean weighted by area.
    pub maximum_shear: f64,
    pub mean_shear: f64,
    /// Share of the covered area sheared more than 0, 1, 2 ... 90 degrees.
    pub shares_above: Vec<f64>,
    /// Deviation of the fibres from the wanted direction; both sets for a fabric.
    pub maximum_deviation: f64,
    pub mean_deviation: f64,
    /// Largest thickness over that of the flat ply.
    pub maximum_thickness_factor: f64,
    /// Share of the body the net reaches, 0 to 1.
    pub coverage: f64,
    /// mm².
    pub covered_area: f64,
    pub pattern_area: f64,
    pub body_area: f64,
}

/// One cell, for a table or a pointer over it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct DrapingCell {
    pub index: usize,
    /// Counted from the start point along warp and weft, -1 before it.
    pub number: [i32; 2],
    /// Degrees; the sign says which way.
    pub shear: f32,
    pub warp_deviation: f32,
    /// Nothing for a unidirectional ply.
    pub weft_deviation: Option<f32>,
    /// On the body, mm².
    pub area: f64,
    pub thickness_factor: f64,
    /// The middle of its part on the body: in space, in the flat pattern and as a
    /// start point.
    pub point: [f64; 3],
    pub pattern_point: [f64; 2],
    pub coordinates: [f64; 2],
}

/// Triangles for drawing. Every cell has corners of its own, so that it can have
/// one colour; `cells` names the cell of each corner.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Triangles {
    /// x, y, z of each corner, three corners to a triangle.
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    /// x, y of the same corners in the flat pattern.
    pub pattern: Vec<f32>,
    pub cells: Vec<u32>,
}

/// Yarns for drawing, as separate pieces of two points each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Yarns {
    /// x, y, z of each point.
    pub positions: Vec<f32>,
    /// x, y of the same points in the flat pattern.
    pub pattern: Vec<f32>,
    /// For each piece 1 if it belongs to a yarn through the start point.
    pub start: Vec<u8>,
}

pub struct DrapedNet {
    pub(super) input: DrapingInput,
    pub(super) lattice: Lattice,
    /// Where the nodes are in the flat pattern.
    pub(super) pattern: Vec<[f64; 2]>,
    body_area: f64,
    /// For each cell the node with the smallest numbers.
    cells: Vec<u32>,
    /// Cell at each node, or `NOTHING`.
    cell_at: Vec<u32>,
    shear: Vec<f32>,
    warp: Vec<f32>,
    weft: Vec<f32>,
    area: Vec<f64>,
    /// Cells cut off at the edge, as polygons in the coordinates of the cell.
    outline: Vec<Option<Vec<[f64; 2]>>>,
    covered_area: f64,
    pattern_area: f64,
}

impl DrapedNet {
    pub(super) fn new(input: DrapingInput, surface: &Surface, lattice: Lattice) -> DrapedNet {
        let pattern = match input.fabric {
            Fabric::Woven => woven_pattern(&input, &lattice),
            Fabric::Unidirectional => fibre_pattern(input.spacing, &lattice),
        };
        let cell_at = vec![NOTHING; lattice.nodes.len()];
        let mut net = DrapedNet {
            input,
            lattice,
            pattern,
            body_area: surface.area(),
            cells: vec![],
            cell_at,
            shear: vec![],
            warp: vec![],
            weft: vec![],
            area: vec![],
            outline: vec![],
            covered_area: 0.0,
            pattern_area: 0.0,
        };
        net.evaluate(surface);
        net
    }

    fn evaluate(&mut self, surface: &Surface) {
        let shape = surface.shape();
        let Lattice { ni, nj, .. } = self.lattice;
        let l = &self.lattice;
        let margin: Vec<f64> = l.nodes.iter().zip(&l.valid).map(|(p, valid)| if *valid { shape.margin(p) } else { f64::NAN }).collect();
        for a in (0..ni - 1).flat_map(|i| (0..nj - 1).map(move |j| i * nj + j)) {
            let corners = [a, a + nj, a + nj + 1, a + 1];
            if corners.iter().any(|q| !l.valid[*q]) {
                continue;
            }
            let m = corners.map(|q| margin[q]);
            if !m.iter().any(|m| *m > 0.0) {
                continue;
            }
            let outline = m.iter().any(|m| *m < 0.0).then(|| clip(&m));
            let share = outline.as_ref().map_or(1.0, |p| polygon_area(p));
            if !(share > 1.0e-9) {
                continue;
            }
            let [pa, pb, pc, pf] = corners.map(|q| &l.nodes[q]);
            // Diagonals of the cell
            let (d, e) = (minus(pc, pa), minus(pf, pb));
            let area = 0.5 * share * norm(&cross(&d, &e));
            let [qa, qb, qc, qf] = corners.map(|q| self.pattern[q]);
            self.covered_area += area;
            self.pattern_area += share * 0.5 * ((qc[0] - qa[0]) * (qf[1] - qb[1]) - (qc[1] - qa[1]) * (qf[0] - qb[0])).abs();

            let middle = [0, 1, 2].map(|k| 0.25 * (pa[k] + pb[k] + pc[k] + pf[k]));
            let normal = surface.normal(&middle);
            let reference = project(&shape.reference(&middle), &normal);
            // Directions of warp and weft against the reference direction
            let angle = |sign: f64| {
                let x = [0, 1, 2].map(|k| d[k] + sign * e[k]);
                dot(&normal, &cross(&reference, &x)).atan2(dot(&x, &reference)).to_degrees()
            };
            let input = &self.input;
            let (shear, weft) = match input.fabric {
                Fabric::Woven => {
                    let opening = 2.0 * norm(&e).atan2(norm(&d));
                    (input.weave_angle - opening.to_degrees(), wrap(angle(1.0) - input.warp_angle - input.weave_angle))
                }
                Fabric::Unidirectional => {
                    let slip = 0.5 * (qc[0] + qf[0] - qa[0] - qb[0]);
                    ((slip / input.spacing).atan().to_degrees(), f64::NAN)
                }
            };
            self.cell_at[a] = self.cells.len() as u32;
            self.cells.push(a as u32);
            self.shear.push(shear as f32);
            self.warp.push(wrap(angle(-1.0) - input.warp_angle) as f32);
            self.weft.push(weft as f32);
            self.area.push(area);
            self.outline.push(outline);
        }
    }

    pub fn input(&self) -> &DrapingInput {
        &self.input
    }

    /// Cells wholly or partly on the body.
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Number of a cell, counted from the start point in warp and weft direction.
    pub fn number(&self, cell: usize) -> [i32; 2] {
        let (a, l) = (self.cells[cell] as usize, &self.lattice);
        [(a / l.nj) as i32 - l.i0 as i32, (a % l.nj) as i32 - l.j0 as i32]
    }

    pub fn cell(&self, [warp, weft]: [i32; 2]) -> Option<usize> {
        let l = &self.lattice;
        let i = usize::try_from(warp + l.i0 as i32).ok().filter(|i| *i < l.ni)?;
        let j = usize::try_from(weft + l.j0 as i32).ok().filter(|j| *j < l.nj)?;
        Some(self.cell_at[l.index(i, j)]).filter(|c| *c != NOTHING).map(|c| c as usize)
    }

    /// Shear angle of each cell, degrees.
    pub fn shear(&self) -> &[f32] {
        &self.shear
    }

    /// Deviation of the warp or the fibres from the wanted direction, degrees.
    pub fn warp_deviation(&self) -> &[f32] {
        &self.warp
    }

    /// The same for the weft; NaN for a unidirectional ply, which has none.
    pub fn weft_deviation(&self) -> &[f32] {
        &self.weft
    }

    /// Area of the part of each cell on the body, mm².
    pub fn area(&self) -> &[f64] {
        &self.area
    }

    /// Thickness over that of the flat ply. The volume of the yarns stays, the area
    /// of a cell goes with the sine of the angle between them: 1/cos γ for a 90°
    /// fabric. A unidirectional ply in simple shear keeps its thickness.
    pub fn thickness_factor(&self, cell: usize) -> f64 {
        match self.input.fabric {
            Fabric::Woven => {
                let angle = self.input.weave_angle;
                angle.to_radians().sin() / (angle - f64::from(self.shear[cell])).to_radians().sin()
            }
            Fabric::Unidirectional => 1.0,
        }
    }

    /// Outline of a cell in its own coordinates, 0 to 1 in warp and weft direction;
    /// cut off at the edge of the body.
    pub fn outline(&self, cell: usize) -> &[[f64; 2]] {
        self.outline[cell].as_deref().unwrap_or(&SQUARE)
    }

    /// Whether the whole cell lies on the body.
    pub fn is_complete(&self, cell: usize) -> bool {
        self.outline[cell].is_none()
    }

    /// Point of a cell at these coordinates.
    pub fn point(&self, cell: usize, at: [f64; 2]) -> Vec3 {
        self.interpolate(&self.lattice.nodes, cell, at)
    }

    /// Point in the flat pattern: the start point is (0, 0), warp in x direction.
    pub fn pattern_point(&self, cell: usize, at: [f64; 2]) -> [f64; 2] {
        self.interpolate(&self.pattern, cell, at)
    }

    fn interpolate<const N: usize>(&self, values: &[[f64; N]], cell: usize, [xi, eta]: [f64; 2]) -> [f64; N] {
        let a = self.cells[cell] as usize;
        let b = a + self.lattice.nj;
        std::array::from_fn(|k| {
            (1.0 - xi) * ((1.0 - eta) * values[a][k] + eta * values[a + 1][k]) + xi * ((1.0 - eta) * values[b][k] + eta * values[b + 1][k])
        })
    }

    /// The cell at this place of the flat pattern.
    pub fn find_cell(&self, x: f64, y: f64) -> Option<usize> {
        (0..self.len()).find(|c| {
            let corners: Vec<[f64; 2]> = self.outline(*c).iter().map(|at| self.pattern_point(*c, *at)).collect();
            let mut inside = false;
            let mut a = corners[corners.len() - 1];
            for b in corners {
                if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                    inside = !inside;
                }
                a = b;
            }
            inside
        })
    }

    /// The cell next to a point on the body, if the net reaches there.
    pub fn nearest_cell(&self, point: &Vec3) -> Option<usize> {
        let mut nearest = (self.input.spacing * self.input.spacing, None);
        for cell in 0..self.len() {
            let d = minus(&self.point(cell, [0.5, 0.5]), point);
            let distance = dot(&d, &d);
            if distance < nearest.0 {
                nearest = (distance, Some(cell));
            }
        }
        nearest.1
    }

    pub fn figures(&self) -> DrapingFigures {
        let woven = self.input.fabric == Fabric::Woven;
        let share = |sum: f64| if self.covered_area > 0.0 { sum / self.covered_area } else { 0.0 };
        let cell = self.input.spacing * self.input.spacing;
        let maximum = |values: &[f32]| {
            let counts = |c: usize| self.is_complete(c) || self.area[c] > MIN_SHARE * cell;
            values.iter().enumerate().filter(|(c, _)| counts(*c)).fold(0.0, |m: f64, (_, v)| m.max(f64::from(v.abs())))
        };
        let mean = |values: &[f32]| share(values.iter().zip(&self.area).map(|(v, a)| a * f64::from(v.abs())).sum());
        // Area in each step of one degree, then added up from above
        let mut above = vec![0.0; 91];
        for (v, a) in self.shear.iter().zip(&self.area) {
            // The last whole angle that is still below
            let last = f64::from(v.abs()).ceil() - 1.0;
            if last >= 0.0 {
                above[(last as usize).min(90)] += a;
            }
        }
        for angle in (0..90).rev() {
            above[angle] += above[angle + 1];
        }
        let thickness = (0..self.len()).filter(|c| self.is_complete(*c)).fold(1.0, |m: f64, c| m.max(self.thickness_factor(c)));
        DrapingFigures {
            cells: self.len(),
            maximum_shear: maximum(&self.shear),
            mean_shear: mean(&self.shear),
            shares_above: above.into_iter().map(share).collect(),
            maximum_deviation: if woven { maximum(&self.warp).max(maximum(&self.weft)) } else { maximum(&self.warp) },
            mean_deviation: if woven { 0.5 * (mean(&self.warp) + mean(&self.weft)) } else { mean(&self.warp) },
            maximum_thickness_factor: thickness,
            coverage: (self.covered_area / self.body_area).min(1.0),
            covered_area: self.covered_area,
            pattern_area: self.pattern_area,
            body_area: self.body_area,
        }
    }

    pub fn triangles(&self) -> Triangles {
        let corners = 3 * self.outline.iter().map(|o| o.as_ref().map_or(2, |o| o.len() - 2)).sum::<usize>();
        let mut t = Triangles {
            positions: Vec::with_capacity(3 * corners),
            normals: Vec::with_capacity(3 * corners),
            pattern: Vec::with_capacity(2 * corners),
            cells: Vec::with_capacity(corners),
        };
        for cell in 0..self.len() {
            let outline = self.outline(cell);
            for k in 2..outline.len() {
                for at in [outline[0], outline[k - 1], outline[k]] {
                    t.positions.extend(self.point(cell, at).map(|v| v as f32));
                    t.normals.extend(self.interpolate(&self.lattice.normals, cell, at).map(|v| v as f32));
                    t.pattern.extend(self.pattern_point(cell, at).map(|v| v as f32));
                    t.cells.push(cell as u32);
                }
            }
        }
        t
    }

    /// What there is to say about one cell.
    pub fn describe(&self, cell: usize, surface: &Surface) -> DrapingCell {
        // The middle of what is on the body, which is what a pointer can be over
        let outline = self.outline(cell);
        let middle = [0, 1].map(|d| outline.iter().map(|p| p[d]).sum::<f64>() / outline.len() as f64);
        let point = self.point(cell, middle);
        let weft = self.weft[cell];
        DrapingCell {
            index: cell,
            number: self.number(cell),
            shear: self.shear[cell],
            warp_deviation: self.warp[cell],
            weft_deviation: (!weft.is_nan()).then_some(weft),
            area: self.area[cell],
            thickness_factor: self.thickness_factor(cell),
            coordinates: surface.coordinates(&point),
            point,
            pattern_point: self.pattern_point(cell, middle),
        }
    }

    /// Yarns to draw so that about 30 show each way.
    pub fn yarn_step(&self) -> usize {
        let mut range = [[0i32; 2]; 2];
        for number in (0..self.len()).map(|c| self.number(c)) {
            for (r, n) in range.iter_mut().zip(number) {
                *r = [r[0].min(n), r[1].max(n + 1)];
            }
        }
        let largest = range.iter().map(|r| r[1] - r[0]).max().unwrap_or(0);
        ((f64::from(largest) / 30.0).round() as usize).max(1)
    }

    /// The yarns, every `step`-th counted from the start point. Across the fibres
    /// of a unidirectional ply there are none, only the line through the start.
    pub fn yarns(&self, step: usize) -> Yarns {
        let step = step.max(1) as i32;
        let woven = self.input.fabric == Fabric::Woven;
        let mut yarns = Yarns::default();
        for cell in 0..self.len() {
            let [i, j] = self.number(cell);
            // Sides of the cell; one that two cells share belongs to the later
            for (axis, value, number) in [(1, 0.0, j), (0, 0.0, i), (1, 1.0, j + 1), (0, 1.0, i + 1)] {
                let wanted = if axis == 1 || woven { number % step == 0 } else { number == 0 };
                let shared = value == 1.0 && self.cell(if axis == 1 { [i, j + 1] } else { [i + 1, j] }).is_some();
                if !wanted || shared {
                    continue;
                }
                // Corners of the outline that lie on this side
                let on: Vec<[f64; 2]> = self.outline(cell).iter().filter(|p| p[axis] == value).copied().collect();
                if on.len() == 2 {
                    for at in on {
                        yarns.positions.extend(self.point(cell, at).map(|v| v as f32));
                        yarns.pattern.extend(self.pattern_point(cell, at).map(|v| v as f32));
                    }
                    yarns.start.push(u8::from(number == 0));
                }
            }
        }
        yarns
    }

    fn values(&self, quantity: DrapingQuantity) -> &[f32] {
        match quantity {
            DrapingQuantity::Shear => &self.shear,
            DrapingQuantity::Warp => &self.warp,
            DrapingQuantity::Weft => &self.weft,
        }
    }

    /// Colour of each cell: red, green, blue. `limit` is the locking angle for the
    /// shear and the end of the scale to both sides for the deviations.
    pub fn colors(&self, quantity: DrapingQuantity, limit: f64) -> Vec<[u8; 3]> {
        self.values(quantity).iter().map(|v| color(quantity, f64::from(*v), limit)).collect()
    }
}

/// Fits the colour of a value to that of the Java version.
fn color(quantity: DrapingQuantity, value: f64, limit: f64) -> [u8; 3] {
    const LIGHT_BLUE: [u8; 3] = [0xE3, 0xEE, 0xF9];
    const DARK_BLUE: [u8; 3] = [0x1D, 0x4F, 0x91];
    const ORANGE: [u8; 3] = [0xF5, 0x9B, 0x2D];
    const BROWN: [u8; 3] = [0x7A, 0x2E, 0x00];
    const NEUTRAL: [u8; 3] = [0xF4, 0xF2, 0xEE];
    const WARM: [u8; 3] = [0xC4, 0x57, 0x0A];
    const UNDEFINED: [u8; 3] = [0xB8, 0xBC, 0xC0];
    let mix = |a: [u8; 3], b: [u8; 3], t: f64| {
        let t = t.clamp(0.0, 1.0);
        std::array::from_fn(|k| (f64::from(a[k]) + t * (f64::from(b[k]) - f64::from(a[k])) + 0.5).floor() as u8)
    };
    if value.is_nan() {
        return UNDEFINED;
    }
    if quantity == DrapingQuantity::Shear {
        // Light to dark blue up to the locking angle, orange beyond. This does not
        // depend on the result, so the colours do not jump while dragging
        let value = value.abs();
        if value <= limit {
            return mix(LIGHT_BLUE, DARK_BLUE, value / limit);
        }
        return mix(ORANGE, BROWN, (value - limit) / (90.0 - limit).max(1.0));
    }
    if value < 0.0 {
        mix(NEUTRAL, DARK_BLUE, -value / limit)
    } else {
        mix(NEUTRAL, WARM, value / limit)
    }
}

fn woven_pattern(input: &DrapingInput, l: &Lattice) -> Vec<[f64; 2]> {
    let h = input.spacing;
    let (s, c) = input.weave_angle.to_radians().sin_cos();
    let at = |i: usize, j: usize| {
        let (i, j) = (i as f64 - l.i0 as f64, j as f64 - l.j0 as f64);
        [h * (i + j * c), h * j * s]
    };
    (0..l.ni).flat_map(|i| (0..l.nj).map(move |j| at(i, j))).collect()
}

/// The fibres keep their distance; along them the arc length counts from the
/// middle line across.
fn fibre_pattern(h: f64, l: &Lattice) -> Vec<[f64; 2]> {
    let mut p = vec![[0.0; 2]; l.nodes.len()];
    let j0 = l.j0;
    // From the first fibre outwards, for a fibre that begins starts beside its neighbour
    for j in (j0..l.nj).chain((0..j0).rev()) {
        let neighbour = if j > j0 { j.checked_sub(1) } else if j < j0 { Some(j + 1) } else { None };
        let mut lay = |i: usize, from: Option<usize>, direction: f64| {
            let q = l.index(i, j);
            let x = match from.map(|f| l.index(f, j)).filter(|f| l.valid[*f]) {
                Some(f) => p[f][0] + direction * norm(&minus(&l.nodes[f], &l.nodes[q])),
                None => neighbour.filter(|_| i != l.i0).map_or(0.0, |n| p[l.index(i, n)][0]),
            };
            p[q] = [x, h * (j as f64 - j0 as f64)];
        };
        for i in l.i0..l.ni {
            lay(i, (i > l.i0).then(|| i - 1), 1.0);
        }
        for i in (0..l.i0).rev() {
            lay(i, Some(i + 1), -1.0);
        }
    }
    p
}

/// The equivalent angle of a fibre above -90° up to 90°.
pub(super) fn wrap(degrees: f64) -> f64 {
    let w = degrees - 180.0 * (degrees / 180.0).round_ties_even();
    if w <= -90.0 {
        w + 180.0
    } else {
        w
    }
}

/// The part of a cell with a positive distance from the edge, which is taken to
/// change linearly between the corners.
fn clip(m: &[f64; 4]) -> Vec<[f64; 2]> {
    let mut p = Vec::with_capacity(8);
    for k in 0..4 {
        let q = (k + 1) % 4;
        if m[k] >= 0.0 {
            p.push(SQUARE[k]);
        }
        if (m[k] >= 0.0) != (m[q] >= 0.0) {
            let t = m[k] / (m[k] - m[q]);
            p.push([0, 1].map(|d| SQUARE[k][d] + t * (SQUARE[q][d] - SQUARE[k][d])));
        }
    }
    p
}

fn polygon_area(p: &[[f64; 2]]) -> f64 {
    let sum: f64 = p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    0.5 * sum.abs()
}
