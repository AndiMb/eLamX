//! From the finite element results to the checks.
//! Reference: eLamX2/Sandwich/src/de/elamx/sandwich/SandwichCalculator.java
//!
//! Two departures from the original: where the iteration finds no buckling or
//! wrinkling load, only that check is missing and not all the others, and a
//! reserve factor that is not a number is reported instead of being passed over.

use super::face::{Face, Mat3};
use super::model;
use super::strength::missing;
use super::{
    SandwichCheck, SandwichDetail, SandwichError, SandwichRequest, SandwichReserve, SandwichStructure, SandwichSummary, SandwichWarning,
};
use crate::clt::{CltLayer, LayerPosition};
use crate::failure::{default_criterion_registry, CriterionRegistry, LayerContext, PUCK_ID};
use crate::model::Material;
use elamx_sandwich_kernel::{solve, Error, Input, Output, Stage};
use std::f64::consts::PI;

/// Points per element: 2 x 2 in the plane, with three each through the thickness.
const POINTS: usize = 4;
const STATIONS: usize = 3;
/// Hoff's factor for foam, reduced for faces that are not quite flat.
const FOAM_WRINKLING: f64 = 0.5;
/// The factor for honeycomb, also reduced; the ideal structure has 0.82.
const HONEYCOMB_WRINKLING: f64 = 0.33;
/// Smaller forces in the faces are rounding errors.
const NO_FORCE: f64 = 1.0e-9;

/// The surfaces for which there are displacements, and the parts for which there
/// are reserve factors.
const BOTTOM: usize = 0;
const MIDDLE: usize = 1;
const TOP: usize = 2;

/// The calculation behind one wrinkling check.
pub struct Strip {
    pub check: SandwichCheck,
    /// Direction of the compression from the x axis, radians.
    pub angle: f64,
    /// Compression there, force per length.
    pub force: f64,
    pub length: f64,
    pub elements: usize,
    pub unknowns: usize,
    /// Critical load of the whole strip; `None` without a result.
    pub eigenvalue: Option<f64>,
    /// How much of the load this face carries.
    pub share: f64,
    /// Critical force per length of the face.
    pub critical: Option<f64>,
}

/// Everything a calculation leaves behind.
pub struct SandwichSolution {
    pub summary: SandwichSummary,
    /// Grid of the results, two steps per element. Between any two lines each
    /// way lies one field.
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Smallest reserve factor through the thickness for each field, all of
    /// x[0] first: lower face, core, upper face. Infinite where nothing is
    /// loaded, NaN where nothing was checked.
    pub fields: [Vec<f64>; 3],
    pub strips: Vec<Strip>,
    /// Mesh lines of the elements.
    pub(super) mesh: [Vec<f64>; 2],
    /// A, B and D of the lower and the upper face, about its own middle.
    pub(super) stiffness: [[Mat3; 3]; 2],
    /// What the finite elements gave.
    pub output: Output,
}

struct Calculation<'a> {
    request: &'a SandwichRequest,
    bottom: Face<'a>,
    top: Face<'a>,
    /// Mesh lines.
    x: Vec<f64>,
    y: Vec<f64>,
    output: Output,
    criteria: CriterionRegistry,
}

#[derive(Clone)]
struct Reserve {
    value: f64,
    point: Option<usize>,
    detail: SandwichDetail,
}

const NONE: Reserve = Reserve { value: f64::INFINITY, point: None, detail: SandwichDetail::None };

impl From<Error> for SandwichError {
    fn from(error: Error) -> Self {
        match error {
            Error::Input => SandwichError::Material,
            Error::Singular => SandwichError::Singular,
            Error::Cancelled => SandwichError::Cancelled,
            Error::NotConverged => SandwichError::NotConverged,
            Error::Memory => SandwichError::Memory,
        }
    }
}

/// Calculates. `progress` hears how much is done, 0 to 1, and answers whether to
/// go on.
pub fn calculate(request: &SandwichRequest, progress: &mut dyn FnMut(f64) -> bool) -> Result<SandwichSolution, SandwichError> {
    let input = &request.input;
    input.check()?;
    let top = Face::new(&request.upper, &request.materials, false)?;
    let bottom = match &request.lower {
        Some(lower) => Face::new(lower, &request.materials, false)?,
        None => Face::new(&request.upper, &request.materials, true)?,
    };
    let structure = model::structure(input, &bottom, &top)?;
    let (x, y) = (structure.x.clone(), structure.y.clone());
    let in_plane = structure.membrane.iter().any(|v| *v != 0.0);
    // Shares of the time, roughly
    let (factor, buckling) = if in_plane { (0.35, 0.55) } else { (0.85, 0.0) };
    let mut output = run(structure, &mut |stage, part| {
        progress(match stage {
            Stage::Factor => factor * part,
            Stage::Buckling => factor + buckling * part,
        })
    })?;
    let finite = |v: &[f64]| v.iter().all(|v| v.is_finite());
    if !finite(&output.displacement) || !finite(&output.face_strain) || !finite(&output.core_stress) || !finite(&output.strain) {
        return Err(SandwichError::Overflow);
    }
    if input.structure == SandwichStructure::Bending {
        rest_on_supports(&mut output, &refine(&x), &refine(&y), input.support_span);
    }
    let calculation = Calculation { request, bottom, top, x, y, output, criteria: default_criterion_registry() };
    calculation.evaluate(factor + buckling, progress)
}

fn run(input: Input, progress: &mut dyn FnMut(Stage, f64) -> bool) -> Result<Output, SandwichError> {
    solve(input, progress).map_err(SandwichError::from)
}

/// Counts the displacements of a specimen from its supports, and their forces as
/// reactions.
///
/// In the kernel the supports are pressures in equilibrium with the load, and
/// three corners of the overhang hold the specimen without a force. That fixes
/// a rigid motion nobody wants to see; the strains do not depend on it.
fn rest_on_supports(output: &mut Output, x: &[f64], y: &[f64], span: f64) {
    let (ni, nj) = (x.len(), y.len());
    let w = |i: usize, j: usize| output.displacement[((MIDDLE * ni + i) * nj + j) * 3 + 2];
    let (left, right) = (nearest(x, -span / 2.0), nearest(x, span / 2.0));
    // w = a + b x + c y: none in the middle of either support, and on average
    // over both no tilt to the side
    let b = (w(right, nj / 2) - w(left, nj / 2)) / (x[right] - x[left]);
    let a = w(left, nj / 2) - b * x[left];
    let c = [left, right].map(|i| w(i, nj - 1) - w(i, 0)).iter().sum::<f64>() / 2.0 / (y[nj - 1] - y[0]);
    let rest = |u: &mut [f64], [x, y, z]: [f64; 3]| {
        u[0] += b * z;
        u[1] += c * z;
        u[2] -= a + b * x + c * y;
    };

    let (nodes, _) = output.raw.nodes.as_chunks::<3>();
    let (low, high) = nodes.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[2]), h.max(p[2])));
    for (n, u) in output.displacement.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        rest(u, [x[n / nj % ni], y[n % nj], [low, 0.0, high][n / nj / ni]]);
    }
    for (p, u) in nodes.iter().zip(output.raw.displacement.as_chunks_mut::<3>().0.iter_mut()) {
        rest(u, *p);
    }
    // The supports press on the lower side, the load on the upper one
    let forces = output.raw.load.as_chunks_mut::<3>().0.iter_mut().zip(output.raw.reaction.as_chunks_mut::<3>().0.iter_mut());
    for (_, (load, reaction)) in nodes.iter().zip(forces).filter(|(p, _)| p[2] == low) {
        for (load, reaction) in load.iter_mut().zip(reaction) {
            *reaction += std::mem::take(load);
        }
    }
}

fn nearest(lines: &[f64], position: f64) -> usize {
    (0..lines.len()).min_by(|a, b| (lines[*a] - position).abs().total_cmp(&(lines[*b] - position).abs())).unwrap_or(0)
}

/// The mesh lines with the centres of the elements between them.
fn refine(lines: &[f64]) -> Vec<f64> {
    let mut fine = vec![lines[0]];
    for pair in lines.windows(2) {
        fine.extend([(pair[0] + pair[1]) / 2.0, pair[1]]);
    }
    fine
}

impl Calculation<'_> {
    fn evaluate(self, done: f64, progress: &mut dyn FnMut(f64) -> bool) -> Result<SandwichSolution, SandwichError> {
        let input = &self.request.input;
        let mut warnings = Vec::new();
        let mut reserves: Vec<(SandwichCheck, Reserve)> = Vec::new();
        let mut fields = [BOTTOM, MIDDLE, TOP].map(|_| vec![f64::NAN; self.points()]);

        for (check, face, part) in [(SandwichCheck::FaceTop, &self.top, TOP), (SandwichCheck::FaceBottom, &self.bottom, BOTTOM)] {
            match self.check_face(check, face, part == TOP) {
                Ok(points) => reserves.push((check, self.store(points, &mut fields[part]))),
                Err(warning) => warnings.push(warning),
            }
        }
        let (shear, normal) = self.check_core();
        reserves.push((SandwichCheck::CoreShear, self.store(shear, &mut fields[MIDDLE])));
        reserves.push((SandwichCheck::CoreNormal, normal));

        let input_loads = [input.nx, input.ny, input.nxy];
        if input.structure == SandwichStructure::Plate && input_loads.iter().any(|v| *v != 0.0) {
            let value = self.output.eigenvalues.first().copied();
            reserves.push((SandwichCheck::Buckling, Reserve { value: value.unwrap_or(f64::INFINITY), ..NONE }));
            if value.is_some() && !self.resolves_mode() {
                warnings.push(SandwichWarning::CoarseMesh);
            }
        }
        let mut strips = Vec::new();
        let left = (1.0 - done) / 2.0;
        self.check_stability(TOP, &mut reserves, &mut warnings, &mut strips, &mut |part| progress(done + left * part))?;
        self.check_stability(BOTTOM, &mut reserves, &mut warnings, &mut strips, &mut |part| progress(done + left + left * part))?;

        reserves.sort_by_key(|(check, _)| *check);
        if reserves.iter().any(|(_, r)| r.value.is_nan()) {
            return Err(SandwichError::Overflow);
        }
        let critical = reserves.iter().filter(|(_, r)| r.value < f64::INFINITY).min_by(|a, b| a.1.value.total_cmp(&b.1.value)).map(|(check, _)| *check);
        let summary = SandwichSummary {
            reserves: reserves
                .into_iter()
                .map(|(check, r)| {
                    let place = r.point.map(|p| position(&self.x, &self.y, p));
                    let value = (r.value < f64::INFINITY).then_some(r.value);
                    SandwichReserve { check, value, x: place.map(|p| p[0]), y: place.map(|p| p[1]), detail: r.detail }
                })
                .collect(),
            critical,
            warnings,
            deflection: self.deflection(),
            area_weight: self.top.area_weight() + self.bottom.area_weight() + input.core_density * input.core_thickness,
            eigenvalues: self.output.eigenvalues.clone(),
            buckling_bound: self.output.buckling_bound,
            thickness: [self.bottom.thickness, input.core_thickness, self.top.thickness],
            unknowns: self.output.unknowns,
            residual: self.output.residual,
        };
        if !summary.area_weight.is_finite() || !summary.deflection.is_finite() {
            return Err(SandwichError::Overflow);
        }
        Ok(SandwichSolution {
            summary,
            x: refine(&self.x),
            y: refine(&self.y),
            fields,
            strips,
            mesh: [self.x, self.y],
            stiffness: [&self.bottom, &self.top].map(|f| [f.a, f.b, f.d]),
            output: self.output,
        })
    }

    /// Displacement w of the middle surface at a point of the refined grid.
    fn middle(&self, u: &[f64], i: usize, j: usize) -> f64 {
        let (ni, nj) = self.grid();
        u[((MIDDLE * ni + i) * nj + j) * 3 + 2]
    }

    fn grid(&self) -> (usize, usize) {
        (2 * self.x.len() - 1, 2 * self.y.len() - 1)
    }

    /// Of the middle surface; the local indentation under the loads does not
    /// count there.
    fn deflection(&self) -> f64 {
        let (ni, nj) = self.grid();
        let u = &self.output.displacement;
        if self.request.input.structure == SandwichStructure::Bending {
            // Counted from the supports already
            return self.middle(u, nearest(&refine(&self.x), 0.0), nj / 2);
        }
        let all = (0..ni).flat_map(|i| (0..nj).map(move |j| (i, j)));
        all.map(|(i, j)| self.middle(u, i, j)).fold(0.0, |largest: f64, w| if w.abs() > largest.abs() { w } else { largest })
    }

    fn points(&self) -> usize {
        self.output.face_strain.len() / 2 / STATIONS / 3
    }

    /// Field of the grid in which a point of an element lies.
    fn cell(&self, point: usize) -> usize {
        let ny = self.y.len() - 1;
        let (element, corner) = (point / POINTS, point % POINTS);
        (2 * (element / ny) + corner / 2) * 2 * ny + 2 * (element % ny) + corner % 2
    }

    /// Strains at the bottom, in the middle and on top of a face, with those of
    /// the loads in the plane.
    fn strain(&self, upper: bool, point: usize) -> [[f64; 3]; 3] {
        let all = &self.output.face_strain;
        let first = if upper { all.len() / 2 } else { 0 } + point * STATIONS * 3;
        [0, 1, 2].map(|s| [0, 1, 2].map(|c| all[first + 3 * s + c] + self.output.strain[c]))
    }

    fn check_face(&self, check: SandwichCheck, face: &Face, upper: bool) -> Result<Vec<Reserve>, SandwichWarning> {
        // Without its strengths a ply cannot be checked, and a check of the
        // others alone would mislead
        for (layer, material) in &face.layers {
            for id in layer.criterion_ids(layer.criterion_id().unwrap_or(PUCK_ID)) {
                let missing = missing(id, material);
                if !missing.is_empty() {
                    return Err(SandwichWarning::MissingStrength { check, material: material.name.clone(), missing });
                }
                if !self.criteria.contains_key(id) {
                    let message = format!("unknown criterion '{id}'");
                    return Err(SandwichWarning::Criterion { check, material: material.name.clone(), message });
                }
            }
        }
        (0..self.points())
            .map(|point| {
                self.check_plies(face, &self.strain(upper, point), point).map_err(|(material, message)| SandwichWarning::Criterion {
                    check,
                    material: material.name.clone(),
                    message,
                })
            })
            .collect()
    }

    fn check_plies<'f>(&self, face: &Face<'f>, strain: &[[f64; 3]; 3], point: usize) -> Result<Reserve, (&'f Material, String)> {
        let mut smallest = NONE;
        let mut z = -1.0;
        for (layer, material) in &face.layers {
            let next = z + 2.0 * layer.thickness / face.thickness;
            for zeta in [z, next] {
                let mut e = [0.0; 6];
                for c in 0..3 {
                    // Parabola through the three places
                    e[c] = strain[1][c] + zeta * (strain[2][c] - strain[0][c]) / 2.0 + zeta * zeta * ((strain[2][c] + strain[0][c]) / 2.0 - strain[1][c]);
                }
                let (value, failure) = self.ply_reserve(layer, material, &e).map_err(|message| (*material, message))?;
                if value < smallest.value {
                    smallest = Reserve { value, point: Some(point), detail: SandwichDetail::Ply { number: layer.number, failure } };
                }
            }
            z = next;
        }
        Ok(smallest)
    }

    /// The smallest over all criteria of the ply.
    fn ply_reserve(&self, layer: &CltLayer, material: &Material, strain: &[f64; 6]) -> Result<(f64, String), String> {
        let (state, _) = layer.stress_state(strain, 0.0, 0.0, LayerPosition::Middle, false);
        let context = LayerContext { angle_deg: layer.angle_deg, embedded: layer.embedded, embedded_thickness: layer.embedded_thickness };
        let mut smallest = (f64::INFINITY, String::new());
        for id in layer.criterion_ids(layer.criterion_id().unwrap_or(PUCK_ID)) {
            let factor = self.criteria[id].reserve_factor(material, Some(&context), &state).map_err(|e| e.0)?;
            if factor.minimal_reserve_factor.is_nan() {
                return Err(format!("the criterion '{id}' has no result for this material"));
            }
            if factor.minimal_reserve_factor < smallest.0 {
                smallest = (factor.minimal_reserve_factor, factor.failure_name);
            }
        }
        Ok(smallest)
    }

    /// Notes the value of each point in its field and returns the smallest.
    fn store(&self, points: Vec<Reserve>, field: &mut [f64]) -> Reserve {
        let mut smallest = NONE;
        for (point, reserve) in points.into_iter().enumerate() {
            field[self.cell(point)] = reserve.value;
            if reserve.value < smallest.value {
                smallest = reserve;
            }
        }
        smallest
    }

    fn check_core(&self) -> (Vec<Reserve>, Reserve) {
        let input = &self.request.input;
        let stress = &self.output.core_stress;
        let points = self.points();
        let layers = stress.len() / (points * STATIONS * 3);
        let (s, c) = input.core_angle.to_radians().sin_cos();
        // 0 where the strength is not given
        let used = |stress: f64, strength: f64| if strength > 0.0 { stress.abs() / strength } else { 0.0 };
        let mut shear = vec![NONE; points];
        let mut normal = NONE;
        for (point, shear) in shear.iter_mut().enumerate() {
            for k in 0..layers * STATIONS {
                let q = ((k / STATIONS * points + point) * STATIONS + k % STATIONS) * 3;
                let (sigma, yz, xz) = (stress[q], stress[q + 1], stress[q + 2]);
                let in_l = used(c * xz + s * yz, input.core_shear_l);
                let in_w = used(c * yz - s * xz, input.core_shear_w);
                let value = 1.0 / in_l.hypot(in_w);
                if value < shear.value {
                    *shear = Reserve { value, point: Some(point), detail: if in_l >= in_w { SandwichDetail::CoreL } else { SandwichDetail::CoreW } };
                }
                let (strength, detail) =
                    if sigma > 0.0 { (input.core_tension, SandwichDetail::Tension) } else { (input.core_compression, SandwichDetail::Compression) };
                let value = 1.0 / used(sigma, strength);
                if value < normal.value {
                    normal = Reserve { value, point: Some(point), detail };
                }
            }
        }
        (shear, normal)
    }

    /// A half wave needs two elements; otherwise the mesh is too stiff and the
    /// buckling factor too high.
    fn resolves_mode(&self) -> bool {
        let (ni, nj) = self.grid();
        let mode = &self.output.modes[0];
        let along_x = (0..nj).map(|j| half_waves((0..ni).map(|i| self.middle(mode, i, j)))).max().unwrap_or(0);
        let along_y = (0..ni).map(|i| half_waves((0..nj).map(|j| self.middle(mode, i, j)))).max().unwrap_or(0);
        4 * along_x < ni && 4 * along_y < nj
    }

    /// Wrinkling and dimpling where the face is compressed most.
    fn check_stability(
        &self,
        part: usize,
        reserves: &mut Vec<(SandwichCheck, Reserve)>,
        warnings: &mut Vec<SandwichWarning>,
        strips: &mut Vec<Strip>,
        progress: &mut dyn FnMut(f64) -> bool,
    ) -> Result<(), SandwichError> {
        let input = &self.request.input;
        let (face, [wrinkling, formula, dimpling]) = if part == TOP {
            (&self.top, [SandwichCheck::WrinklingTop, SandwichCheck::WrinklingFormulaTop, SandwichCheck::DimplingTop])
        } else {
            (&self.bottom, [SandwichCheck::WrinklingBottom, SandwichCheck::WrinklingFormulaBottom, SandwichCheck::DimplingBottom])
        };
        let cell = input.core_cell;
        let (mut wrinkles, mut dimples) = (NONE, NONE);
        let (mut force, mut angle) = (0.0, 0.0);
        for point in 0..self.points() {
            let n = face.forces(&self.strain(part == TOP, point));
            let compression = ((n[0] - n[1]) / 2.0).hypot(n[2]) - (n[0] + n[1]) / 2.0;
            if compression <= NO_FORCE {
                continue;
            }
            // Direction of the largest compression
            let direction = (2.0 * n[2]).atan2(n[0] - n[1]) / 2.0 + PI / 2.0;
            let bending = face.bending(direction);
            // A face with the same bending stiffness: E = 12 D / t³
            let modulus = 12.0 * bending / face.thickness.powi(3);
            let limit = face.thickness * self.wrinkling_stress(modulus, face.thickness, model::core_shear_stiffness(input, direction));
            let detail = SandwichDetail::Direction { angle: normalise((direction.to_degrees() + 0.5).floor()) };
            if limit / compression < wrinkles.value {
                wrinkles = Reserve { value: limit / compression, point: Some(point), detail: detail.clone() };
                (force, angle) = (compression, direction);
            }
            let cells = 24.0 * bending / (cell * cell) / compression;
            if cell > 0.0 && cells < dimples.value {
                dimples = Reserve { value: cells, point: Some(point), detail };
            }
        }
        if force == 0.0 {
            reserves.push((wrinkling, NONE));
        } else {
            let strip = self.wrinkling(wrinkling, face, part == TOP, angle, force, progress)?;
            match strip.critical {
                Some(critical) => reserves.push((wrinkling, Reserve { value: critical / force, ..wrinkles.clone() })),
                None => warnings.push(SandwichWarning::NoResult { check: wrinkling }),
            }
            strips.push(strip);
        }
        reserves.push((formula, wrinkles));
        if cell > 0.0 {
            reserves.push((dimpling, dimples));
        }
        Ok(())
    }

    fn wrinkling(
        &self,
        check: SandwichCheck,
        face: &Face,
        inner_at_bottom: bool,
        angle: f64,
        force: f64,
        progress: &mut dyn FnMut(f64) -> bool,
    ) -> Result<Strip, SandwichError> {
        let input = model::strip(&self.request.input, face, inner_at_bottom, angle)?;
        let (length, elements) = (input.x[input.x.len() - 1] - input.x[0], input.x.len() - 1);
        let wave = run(input, &mut |stage, part| {
            progress(match stage {
                Stage::Factor => 0.3 * part,
                Stage::Buckling => 0.3 + 0.7 * part,
            })
        });
        let wave = match wave {
            Ok(wave) => wave,
            Err(SandwichError::Cancelled) => return Err(SandwichError::Cancelled),
            Err(_) => return Ok(Strip { check, angle, force, length, elements, unknowns: 0, eigenvalue: None, share: f64::NAN, critical: None }),
        };
        let share = strip_share(face, wave.strain, angle);
        let eigenvalue = wave.eigenvalues.first().copied();
        let critical = eigenvalue.map(|v| v * share).filter(|v| v.is_finite() && *v > 0.0);
        Ok(Strip { check, angle, force, length, elements, unknowns: wave.unknowns, eigenvalue, share, critical })
    }

    /// A honeycomb is soft in its plane. Its shear is therefore the same through
    /// the thickness and does not support the face; only the stiffness through
    /// the thickness does. Hoff's formula would be on the unsafe side there.
    fn wrinkling_stress(&self, modulus: f64, thickness: f64, shear_modulus: f64) -> f64 {
        let input = &self.request.input;
        if input.core_cell > 0.0 {
            HONEYCOMB_WRINKLING * (modulus * input.core_et * thickness / input.core_thickness).sqrt()
        } else {
            FOAM_WRINKLING * (modulus * input.core_et * shear_modulus).cbrt()
        }
    }
}

/// Where an integration point is.
pub(super) fn position(x: &[f64], y: &[f64], point: usize) -> [f64; 2] {
    let ny = y.len() - 1;
    let (element, corner) = (point / POINTS, point % POINTS);
    let at = |lines: &[f64], i: usize, side: usize| {
        let gauss = if side == 0 { -1.0 } else { 1.0 } / 3f64.sqrt();
        (lines[i] + lines[i + 1]) / 2.0 + gauss * (lines[i + 1] - lines[i]) / 2.0
    };
    [at(x, element / ny, corner / 2), at(y, element % ny, corner % 2)]
}

fn half_waves(w: impl Iterator<Item = f64>) -> usize {
    let mut last = 0.0;
    let mut count = 0;
    for value in w {
        if value.abs() > 0.05 && value * last <= 0.0 {
            count += 1;
            last = value;
        }
    }
    count
}

/// Force in one face of the strip under the load 1.
fn strip_share(face: &Face, [ex, ey, gxy]: [f64; 3], angle: f64) -> f64 {
    let (s, c) = angle.sin_cos();
    // Back to the axes of the plate
    let e = [c * c * ex + s * s * ey - s * c * gxy, s * s * ex + c * c * ey + s * c * gxy, 2.0 * s * c * (ex - ey) + (c * c - s * s) * gxy];
    let n = face.forces(&[e; 3]);
    -(c * c * n[0] + s * s * n[1] + 2.0 * s * c * n[2])
}

/// Angle above -90 up to 90 degrees.
fn normalise(degrees: f64) -> f64 {
    let angle = degrees % 180.0;
    if angle > 90.0 {
        angle - 180.0
    } else if angle <= -90.0 {
        angle + 180.0
    } else {
        angle
    }
}
