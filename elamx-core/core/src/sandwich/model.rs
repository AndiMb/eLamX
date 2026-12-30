//! The finite element models: the structure itself, and a strip for wrinkling.
//! Reference: eLamX2/Sandwich/src/de/elamx/sandwich/SandwichModel.java

use super::face::Face;
use super::{EdgeSupport, SandwichError, SandwichInput, SandwichStructure};
use elamx_sandwich_kernel::element::rotate;
use elamx_sandwich_kernel::{Edge, Input, Material, Ply, Pressure};
use std::f64::consts::PI;

const MODES: usize = 5;
/// The strip holds several waves, so that the worst length can set in.
const STRIP_WAVES: f64 = 6.0;
const STRIP_ELEMENTS_PER_WAVE: f64 = 10.0;
/// More elements than this along a specimen are not worth starting: it is far
/// longer than the span that sets their size.
const MAX_ALONG: f64 = 2000.0;

fn core(input: &SandwichInput, thickness: f64, rotation: f64) -> Result<Ply, SandwichError> {
    let (el, ew, et, nu) = (input.core_el, input.core_ew, input.core_et, input.core_nulw);
    // Under compression through the thickness the contraction in the plane is
    // nu, so for a honeycomb it is almost 0 the other way round
    let material = Material {
        e: [el, ew, et],
        nu: [nu, nu * (el / et).min(1.0), nu * (ew / et).min(1.0)],
        g: [input.core_glw, input.core_glt, input.core_gwt],
    };
    let c = material.stiffness().ok_or(SandwichError::Material)?;
    Ok(Ply { t: thickness, c: rotate(&c, input.core_angle - rotation), prestress: [0.0; 3] })
}

pub fn structure(input: &SandwichInput, bottom: &Face, top: &Face) -> Result<Input, SandwichError> {
    let n = input.mesh.core_layers();
    let mut layers = vec![bottom.plies(0.0, false)?];
    for _ in 0..n {
        layers.push(vec![core(input, input.core_thickness / n as f64, 0.0)?]);
    }
    layers.push(top.plies(0.0, false)?);
    match input.structure {
        SandwichStructure::Plate => Ok(plate(input, layers)),
        SandwichStructure::Bending => bending(input, layers),
    }
}

fn plate(input: &SandwichInput, layers: Vec<Vec<Ply>>) -> Input {
    let (l, w) = (input.length, input.width);
    let elements = input.mesh.elements() as f64;
    // Fewer elements along the shorter side but enough for several half waves;
    // an even number for the node in the middle
    let count = |side: f64, other: f64| 2 * (elements * (side / other).clamp(0.4, 1.0) / 2.0).ceil() as usize;
    let pressures = if input.pressure == 0.0 { vec![] } else { vec![Pressure { top: true, x: [-l, l], y: [-w, w], value: input.pressure }] };
    Input {
        x: lines(l, count(l, w)),
        y: lines(w, count(w, l)),
        layers,
        edges: input.edges.map(|e| match e {
            EdgeSupport::Free => Edge::Free,
            EdgeSupport::Simple => Edge::Simple,
            EdgeSupport::Clamped => Edge::Clamped,
        }),
        pressures,
        membrane: [input.nx, input.ny, input.nxy],
        modes: MODES,
        strip: false,
    }
}

fn lines(length: f64, elements: usize) -> Vec<f64> {
    (0..=elements).map(|i| length * (i as f64 / elements as f64 - 0.5)).collect()
}

fn bending(input: &SandwichInput, layers: Vec<Vec<Ply>>) -> Result<Input, SandwichError> {
    let (l, w, span, pad) = (input.length, input.width, input.support_span, input.pad_width);
    let line = input.force / (pad * w);
    let mut marks = vec![-l / 2.0, 0.0, l / 2.0];
    let mut pressures = Vec::new();
    let mut add = |top: bool, center: f64, value: f64| {
        marks.extend([center - pad / 2.0, center, center + pad / 2.0]);
        pressures.push(Pressure { top, x: [center - pad / 2.0, center + pad / 2.0], y: [-w, w], value });
    };
    // The supports act as pressures in equilibrium with the loads, so there is
    // no notch at a support
    for center in [-span / 2.0, span / 2.0] {
        add(false, center, line / 2.0);
    }
    if input.load_span > 0.0 {
        for center in [-input.load_span / 2.0, input.load_span / 2.0] {
            add(true, center, -line / 2.0);
        }
    } else {
        add(true, 0.0, -line);
    }
    marks.sort_unstable_by(f64::total_cmp);
    let size = span / input.mesh.elements() as f64;
    if !(l / size <= MAX_ALONG) {
        return Err(SandwichError::Memory);
    }
    let mut last = marks[0];
    let mut x = vec![last];
    for mark in marks {
        // Marks at almost the same place become one
        if mark - last > 1.0e-6 * l {
            let n = ((mark - last) / size - 1.0e-9).ceil() as usize;
            x.extend((1..=n).map(|i| last + (mark - last) * i as f64 / n as f64));
            last = mark;
        }
    }
    let across = 2 * ((w / size / 2.0 + 0.5).floor().clamp(2.0, 6.0) as usize);
    Ok(Input { x, y: lines(w, across), layers, edges: [Edge::Free; 4], pressures, membrane: [0.0; 3], modes: 0, strip: false })
}

/// Shear stiffness of the core through the thickness in one direction.
pub fn core_shear_stiffness(input: &SandwichInput, angle: f64) -> f64 {
    let c = (angle - input.core_angle.to_radians()).cos();
    input.core_glt * c * c + input.core_gwt * (1.0 - c * c)
}

/// A narrow strip along the compression with two equal faces. It is as long as
/// several waves and periodic in x, but no longer than the plate.
///
/// * `inner_at_bottom` - the lower side of `face` lies at the core
/// * `angle` - of the compression, from the x axis
pub fn strip(input: &SandwichInput, face: &Face, inner_at_bottom: bool, angle: f64) -> Result<Input, SandwichError> {
    // Foundation of an isotropic half space with nu = 0.3 for each wave number;
    // only to choose the mesh
    let foundation = 0.95 * (input.core_et * core_shear_stiffness(input, angle)).sqrt();
    let wave = 2.0 * PI / (foundation / 2.0 / face.bending(angle)).cbrt();
    let length = (STRIP_WAVES * wave).min(input.length.max(input.width));
    // On a short plate the plate sets the wavelength; at least one wave fits
    let elements = (STRIP_ELEMENTS_PER_WAVE * length / wave).ceil().clamp(STRIP_ELEMENTS_PER_WAVE, STRIP_WAVES * STRIP_ELEMENTS_PER_WAVE);
    if !(length > 0.0) || !elements.is_finite() {
        return Err(SandwichError::Overflow);
    }
    let rotation = angle.to_degrees();
    // The wave dies away from the face, so the elements are thin there
    let mut half = Vec::new();
    let mut rest = input.core_thickness / 2.0;
    let mut t = 0.08 * wave;
    while rest > 1.5 * t && half.len() < 6 {
        half.push(t);
        rest -= t;
        t *= 1.8;
    }
    half.push(rest);
    let mut layers = vec![face.plies(rotation, inner_at_bottom)?];
    for t in half.iter().chain(half.iter().rev()) {
        layers.push(vec![core(input, *t, rotation)?]);
    }
    layers.push(face.plies(rotation, !inner_at_bottom)?);
    Ok(Input {
        x: lines(length, elements as usize),
        y: vec![0.0, length / elements],
        layers,
        edges: [Edge::Free; 4],
        pressures: vec![],
        membrane: [-1.0, 0.0, 0.0],
        modes: 1,
        strip: true,
    })
}
