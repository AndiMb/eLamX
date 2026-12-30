//! The failure body as it is drawn: a mesh whose lines run along the body's
//! edges.
//! Reference: eLamX2/Laminate/src/de/elamx/laminate/failure/FailureBodyMesh.java
//! and the `getAsMesh` of `MaxStrain` and `ZTL`.
//!
//! The spherical grid of [`failure_envelope`] puts its points where the angles
//! fall, so a face reaching over an edge of the body cuts it off. Here the
//! columns run from the tips on the fibre axis to the plane without fibre
//! stress, with a point exactly where the kind of failure changes and a column
//! at every kink across. Each surface bounded that way is a patch with points
//! of its own.

use super::envelope::{failure_envelope, local_compliance};
use super::quadratic::normalized_f12;
use super::{Criterion, CriterionError, FailureType, Parameters};
use crate::mathtools::{self, Matrix};
use crate::model::{Material, StressStrainState};
use serde::Serialize;
use std::f64::consts::{FRAC_PI_2, PI};

/// Rows of points in the local system `[sigma_par, sigma_nor, tau]`. Neighbours
/// form a face, unless one is `None`: a direction without failure.
pub type Patch = Vec<Vec<Option<[f64; 3]>>>;

/// A failure body as patches, each one smooth.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
pub struct FailureBody {
    #[cfg_attr(feature = "ts", ts(type = "Array<Array<Array<[number, number, number] | null>>>"))]
    pub patches: Vec<Patch>,
}

/// How a criterion's body is meshed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyShape {
    /// Directions spread evenly, whatever the body looks like.
    Grid,
    /// Patches that end where the kind of failure changes or the rim kinks.
    Edges,
    /// `Grid` or `Edges`, whichever keeps closer to the body of the material.
    Closer,
    /// The box between the strengths.
    StressBox,
    /// The box between the strain limits.
    StrainBox,
    /// The Tsai-Wu ellipsoid with the first parameter as normalised `f12`, cut
    /// off at the strengths along the fibres.
    CutEllipsoid,
}

/// Distance to the plane without fibre stress at which the formulas of a side still hold.
const SIDE: f64 = 1.0e-6;
/// A change of slope, relative to the value, from which it is a kink.
const KINK: f64 = 0.05;
/// Smallest width of a patch in both directions of the mesh.
const MIN_WIDTH: f64 = 1.0e-3;
/// Smallest distance of the angles at which patches end.
const MIN_DISTANCE: f64 = 0.02;

/// `criterion`'s failure body for `material`. `quality` 1.0 is the default.
pub fn failure_body(criterion: &dyn Criterion, material: &Material, quality: f64) -> Result<FailureBody, CriterionError> {
    let shape = criterion.body_shape();
    if shape != BodyShape::Grid {
        let parameters = criterion.resolve(material)?;
        if let Some(note) = criterion.input_error(material, &parameters) {
            return Err(CriterionError(format!("no failure body: {note}")));
        }
        let mesh = EdgeMesh::new(criterion, material, &parameters, quality);
        let patches = match shape {
            BodyShape::StressBox => stress_box(material),
            BodyShape::StrainBox => strain_box(material, &parameters),
            BodyShape::CutEllipsoid => cut_ellipsoid(material, normalized_f12(material, parameters[0]), quality),
            _ => mesh.patches(),
        };
        // An open body has no such mesh; the grid shows what there is of it.
        if patches.iter().flatten().flatten().flatten().flatten().all(|v| v.is_finite()) {
            if shape == BodyShape::Closer {
                let grid = vec![failure_envelope(criterion, material, quality)?.points];
                if mesh.deviation(&grid) <= mesh.deviation(&patches) {
                    return Ok(FailureBody { patches: grid });
                }
            }
            return Ok(FailureBody { patches });
        }
    }
    Ok(FailureBody { patches: vec![failure_envelope(criterion, material, quality)?.points] })
}

/// The six faces between the strengths, exactly.
fn stress_box(m: &Material) -> Vec<Patch> {
    six_faces([[m.r_par_ten, -m.r_par_com], [m.r_nor_ten, -m.r_nor_com], [m.r_shear, -m.r_shear]], |corner| corner)
}

/// The six faces between the strain limits, exactly.
fn strain_box(material: &Material, &[eps_x, eps_y, gamma_xy, _]: &Parameters) -> Vec<Patch> {
    let stiffness = mathtools::get_inverse(&local_compliance(material));
    six_faces([eps_x, eps_y, gamma_xy].map(|limit| [limit, -limit]), |strain| {
        let stress = mathtools::mat_vec_mult(&stiffness, &strain);
        [stress[0], stress[1], stress[2]]
    })
}

/// The box between two limits on each axis, its corners taken to stresses.
fn six_faces(limits: [[f64; 2]; 3], stress: impl Fn([f64; 3]) -> [f64; 3]) -> Vec<Patch> {
    let mut patches = Vec::with_capacity(6);
    for axis in 0..3 {
        for limit in limits[axis] {
            let corner = |a: usize, b: usize| {
                let mut corner = [limit; 3];
                corner[(axis + 1) % 3] = limits[(axis + 1) % 3][a];
                corner[(axis + 2) % 3] = limits[(axis + 2) % 3][b];
                Some(stress(corner))
            };
            patches.push(vec![vec![corner(1, 1), corner(0, 1)], vec![corner(1, 0), corner(0, 0)]]);
        }
    }
    patches
}

/// Rings of constant fibre stress around the ellipsoid and the two plane ends.
/// Every ring is an ellipse `centre + half * cos`, `half * sin`. The fibre axis
/// meets the ends on their rims, so no mesh of directions around it fits them.
fn cut_ellipsoid(m: &Material, f12: f64, quality: f64) -> Vec<Patch> {
    let rows = ((quality * 30.0) as usize).max(2);
    let columns = 2 * rows;
    let f1 = 1.0 / m.r_par_ten - 1.0 / m.r_par_com;
    let f2 = 1.0 / m.r_nor_ten - 1.0 / m.r_nor_com;
    let f11 = 1.0 / (m.r_par_ten * m.r_par_com);
    let f22 = 1.0 / (m.r_nor_ten * m.r_nor_com);
    // The square of `f22 * half`, a parabola `a x^2 + b x + c` in the fibre
    // stress x that is 0 at the tips of the whole ellipsoid.
    let (a, b, c) = (f12 * f12 - f11 * f22, f2 * f12 - f1 * f22, 0.25 * f2 * f2 + f22);
    let middle = -0.5 * b / a;
    let reach = (middle * middle - c / a).sqrt();
    // Equal steps of the angle along the ellipsoid turn it by the same amount each.
    let angle = |x: f64| ((x - middle) / reach).clamp(-1.0, 1.0).acos();
    let (from, to) = (angle(m.r_par_ten), angle(-m.r_par_com));
    let ring = |i: usize| -> Vec<[f64; 3]> {
        let x = match i {
            0 => m.r_par_ten,
            _ if i == rows => -m.r_par_com,
            _ => middle + reach * (from + (to - from) * i as f64 / rows as f64).cos(),
        };
        let centre = -(0.5 * f2 + f12 * x) / f22;
        let half = ((a * x + b) * x + c).max(0.0).sqrt() / f22;
        (0..=columns)
            .map(|j| {
                // The last point is the first one, to the bit.
                let (sin, cos) = (2.0 * PI * (j % columns) as f64 / columns as f64).sin_cos();
                [x, centre + half * cos, half * f22.sqrt() * m.r_shear * sin]
            })
            .collect()
    };
    let rings: Vec<_> = (0..=rows).map(ring).collect();
    let end = |rim: &Vec<[f64; 3]>| {
        let centre = [rim[0][0], 0.5 * (rim[0][1] + rim[rows][1]), 0.0];
        vec![vec![centre; columns + 1], rim.clone()]
    };
    let patches = [end(&rings[0]), end(&rings[rows]), rings];
    patches.into_iter().map(|patch| patch.into_iter().map(|row| row.into_iter().map(Some).collect()).collect()).collect()
}

struct EdgeMesh<'a> {
    criterion: &'a dyn Criterion,
    material: &'a Material,
    parameters: &'a Parameters,
    compliance: Matrix,
    /// Per patch from a tip to the plane without fibre stress.
    rows: usize,
    /// On half the circumference.
    columns: usize,
    /// The kind of failure at the tips under tension and compression.
    tips: [Option<FailureType>; 2],
}

/// `side` is the sign of the fibre stress, `v` the angle around its axis (0 for
/// tension and pi for compression across the fibres), `u` runs from 0 at the
/// tip to 1 in the plane without fibre stress.
impl<'a> EdgeMesh<'a> {
    fn new(criterion: &'a dyn Criterion, material: &'a Material, parameters: &'a Parameters, quality: f64) -> Self {
        let mut mesh = EdgeMesh {
            criterion,
            material,
            parameters,
            compliance: local_compliance(material),
            rows: ((quality * 8.0) as usize).max(1),
            columns: ((quality * 30.0) as usize).max(2),
            tips: [None; 2],
        };
        mesh.tips = [1.0, -1.0].map(|side| mesh.kind(side, 0.0, 0.0));
        mesh
    }

    fn patches(&self) -> Vec<Patch> {
        let ends = self.ends();
        let rows = [1.0, -1.0].map(|side| {
            // Where a side fails in one way only, one patch reaches from the tip to the plane.
            let split = ends.windows(2).any(|w| self.changes(side, 0.5 * (w[0] + w[1])));
            if split { self.rows } else { 2 * self.rows }
        });
        let mut patches = Vec::new();
        for w in ends.windows(2) {
            let (from, to) = (w[0], w[1]);
            let count = ((self.columns as f64 * (to - from) / PI).round() as usize).max(1);
            // An edge that runs out at the end is steep there and needs denser columns.
            let start = if self.is_tip(from, to) { 0.0 } else { 0.5 };
            let end = if self.is_tip(to, from) { 1.0 } else { 0.5 };
            let v: Vec<f64> = (0..=count)
                .map(|j| {
                    let mut t = j as f64 / count as f64;
                    if start < end {
                        let (first, last) = ((start * PI).cos(), (end * PI).cos());
                        t = (first - ((start + t * (end - start)) * PI).cos()) / (first - last);
                    }
                    from + (to - from) * t
                })
                .collect();
            let tension = self.add_faces(&mut patches, 1.0, &v, rows[0]);
            let compression = self.add_faces(&mut patches, -1.0, &v, rows[1]);
            // Where the formulas for tension and compression along the fibres
            // differ at stress 0, a step closes the body.
            let differ = tension.iter().zip(&compression).any(|(t, c)| {
                (t[1].hypot(t[2]) / c[1].hypot(c[2]) - 1.0).abs() > 1.0e-5
            });
            if differ {
                add(&mut patches, vec![tension, compression]);
            }
        }
        patches
    }

    /// How far the middle of a face is from the body at most, as the difference
    /// of its exposure from 1. Infinite where a face is missing.
    fn deviation(&self, patches: &[Patch]) -> f64 {
        let mut largest = 0.0_f64;
        for rows in patches.iter().flat_map(|patch| patch.windows(2)) {
            for (a, b) in rows[0].windows(2).zip(rows[1].windows(2)) {
                let [Some(p), Some(q), Some(r), Some(s)] = [a[0], a[1], b[0], b[1]] else { return f64::INFINITY };
                let middle = std::array::from_fn(|i| (p[i] + q[i] + r[i] + s[i]) / 4.0);
                // Without fibre stress the middle is on a step of the body, not beside it.
                if middle[0] != 0.0 {
                    largest = largest.max((1.0 / self.evaluate(middle).0 - 1.0).abs());
                }
            }
        }
        largest
    }

    /// Whether the edge between the kinds of failure reaches the plane without
    /// fibre stress at `v`, coming from `other`.
    fn is_tip(&self, v: f64, other: f64) -> bool {
        let middle = 0.5 * (v + other);
        [1.0, -1.0].iter().any(|&side| self.changes(side, middle) && !self.changes(side, v))
    }

    fn direction(&self, side: f64, v: f64, u: f64) -> [f64; 3] {
        let m = self.material;
        let (sin, cos) = (u * FRAC_PI_2).sin_cos();
        let normal = v.cos();
        [
            side * cos * if side > 0.0 { m.r_par_ten } else { m.r_par_com },
            sin * normal * if normal > 0.0 { m.r_nor_ten } else { m.r_nor_com },
            sin * v.sin() * m.r_shear,
        ]
    }

    /// The reserve factor and the kind of failure, NaN where there is none.
    fn evaluate(&self, stress: [f64; 3]) -> (f64, Option<FailureType>) {
        let strain = mathtools::mat_vec_mult(&self.compliance, &stress);
        let state = StressStrainState { stress, strain: [strain[0], strain[1], strain[2]] };
        match self.criterion.evaluate_stable(self.material, self.parameters, None, &state) {
            Ok(verdict) if verdict.factor >= 0.0 => (verdict.factor, Some(verdict.failure_type)),
            _ => (f64::NAN, None),
        }
    }

    /// The reciprocal of the reserve factor on the rim of a side.
    fn exposure(&self, side: f64, v: f64) -> f64 {
        1.0 / self.evaluate(self.direction(side, v, 1.0 - SIDE)).0
    }

    fn kind(&self, side: f64, v: f64, u: f64) -> Option<FailureType> {
        self.evaluate(self.direction(side, v, u)).1
    }

    fn is_tip_kind(&self, side: f64, v: f64, u: f64) -> bool {
        self.kind(side, v, u) == self.tips[usize::from(side < 0.0)]
    }

    /// Whether the tip's kind of failure ends before the plane without fibre stress.
    fn changes(&self, side: f64, v: f64) -> bool {
        !self.is_tip_kind(side, v, 1.0 - MIN_WIDTH)
    }

    /// `u` at which the tip's kind of failure ends, 1 without a change.
    fn find_change(&self, side: f64, v: f64) -> f64 {
        if !self.changes(side, v) {
            return 1.0;
        }
        bisect(0.0, 1.0 - MIN_WIDTH, 1.0e-6, |u| self.is_tip_kind(side, v, u)).0
    }

    /// Angles at which patches end, ascending.
    fn ends(&self) -> Vec<f64> {
        const STEPS: usize = 20;
        let mut ends = vec![0.0, FRAC_PI_2, PI];
        let width = (FRAC_PI_2 - 2.0 * MIN_WIDTH) / STEPS as f64;
        for find in [Self::find_end_of_change, Self::find_kink] {
            for side in [1.0, -1.0] {
                for i in 0..2 * STEPS {
                    let low = (i / STEPS) as f64 * FRAC_PI_2 + MIN_WIDTH + (i % STEPS) as f64 * width;
                    if let Some(v) = find(self, side, low, low + width) {
                        if ends.iter().all(|end| (end - v).abs() >= MIN_DISTANCE) {
                            ends.push(v);
                        }
                    }
                }
            }
        }
        ends.sort_by(f64::total_cmp);
        ends
    }

    /// Where the edge between two kinds of failure reaches the plane without
    /// fibre stress, on the side where the patch has run out.
    fn find_end_of_change(&self, side: f64, low: f64, high: f64) -> Option<f64> {
        let changes = self.changes(side, low);
        if changes == self.changes(side, high) {
            return None;
        }
        let (low, high) = bisect(low, high, 1.0e-7, |v| self.changes(side, v) == changes);
        Some(if changes { high } else { low })
    }

    /// A kink of the rim in the plane without fibre stress: its slope jumps.
    fn find_kink(&self, side: f64, mut low: f64, mut high: f64) -> Option<f64> {
        let mut slope_low = self.slope(side, low);
        let mut slope_high = self.slope(side, high);
        while (slope_high - slope_low).abs() > KINK {
            if high - low < 1.0e-6 {
                return Some(0.5 * (low + high));
            }
            let middle = 0.5 * (low + high);
            let slope = self.slope(side, middle);
            if (slope - slope_low).abs() > (slope_high - slope).abs() {
                (high, slope_high) = (middle, slope);
            } else {
                (low, slope_low) = (middle, slope);
            }
        }
        None
    }

    fn slope(&self, side: f64, v: f64) -> f64 {
        const H: f64 = 1.0e-7;
        let value = self.exposure(side, v);
        (self.exposure(side, v + H) - value) / (H * value)
    }

    /// Adds the two patches of a side between the angles `v` and returns the
    /// points in the plane without fibre stress.
    fn add_faces(&self, patches: &mut Vec<Patch>, side: f64, v: &[f64], rows: usize) -> Vec<[f64; 3]> {
        let changes: Vec<f64> = v.iter().map(|&v| self.find_change(side, v)).collect();
        let point = |v: f64, u: f64| {
            // The reserve factor belongs to the side also where the point lies on the plane.
            let factor = self.evaluate(self.direction(side, v, u.min(1.0 - SIDE))).0;
            let [parallel, normal, shear] = self.direction(side, v, u);
            [if u == 1.0 { 0.0 } else { parallel * factor }, normal * factor, shear * factor]
        };
        let patch = |from: &dyn Fn(usize) -> f64, to: &dyn Fn(usize) -> f64| -> Vec<Vec<[f64; 3]>> {
            (0..=rows)
                .map(|i| {
                    let t = i as f64 / rows as f64;
                    let u = |j| if i == rows { to(j) } else { from(j) + t * (to(j) - from(j)) };
                    v.iter().enumerate().map(|(j, &v)| point(v, u(j))).collect()
                })
                .collect()
        };
        let first = patch(&|_| 0.0, &|j| changes[j]);
        let mut rim = first[rows].clone();
        add(patches, first);
        if changes.iter().any(|&u| u < 1.0) {
            let second = patch(&|j| changes[j], &|_| 1.0);
            rim.clone_from(&second[rows]);
            add(patches, second);
        }
        rim
    }
}

/// Adds a patch and its mirror image for shear the other way.
fn add(patches: &mut Vec<Patch>, patch: Vec<Vec<[f64; 3]>>) {
    for mirror in [1.0, -1.0] {
        patches.push(patch.iter().map(|row| row.iter().map(|&[x, y, z]| Some([x, y, mirror * z])).collect()).collect());
    }
}

/// Narrows down where `holds` changes from true at `low` to false at `high`.
fn bisect(mut low: f64, mut high: f64, width: f64, holds: impl Fn(f64) -> bool) -> (f64, f64) {
    while high - low > width {
        let middle = 0.5 * (low + high);
        if holds(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low, high)
}
