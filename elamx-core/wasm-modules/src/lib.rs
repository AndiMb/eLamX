//! WebAssembly bindings for draping and sandwich panels.
//!
//! A module of its own beside `elamx-wasm`: most sessions open neither, so the
//! start of the app should not wait for them, and it is built with vector
//! instructions and for speed. Small things cross the boundary as JSON as they do
//! there; nets and fields as typed arrays, because a net is drawn anew at every
//! step of a drag.
//!
//! Errors are thrown as a JSON string of [`SandwichError`]'s shape, `code` first,
//! for drapings as well. The numbers of the results are read once each: a getter
//! that returns an array makes a copy.

use elamx_core::draping::{self, Body, BodyParameter, DrapedNet, DrapingInput, DrapingQuantity, SpacingRange, Surface, Triangles, Yarns, BODIES};
use elamx_core::raw::RawOptions;
use elamx_core::sandwich::{self, SandwichError, SandwichInput, SandwichRequest, SandwichSolution, CORE_TEMPLATES, SANDWICH_VALUES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// Routes Rust panics to `console.error`, as in `elamx-wasm`.
#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
extern "C" {
    /// `(done: number) => boolean | undefined` - what is done, 0 to 1; `false`
    /// stops the calculation.
    #[wasm_bindgen(typescript_type = "(done: number) => boolean | void")]
    pub type ProgressCallback;
    #[wasm_bindgen(structural, method, js_name = call)]
    fn call(this: &ProgressCallback, context: &JsValue, done: f64) -> JsValue;
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("plain data can be written as JSON")
}

fn thrown(error: &SandwichError) -> JsValue {
    JsValue::from_str(&json(error))
}

fn parse<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, JsValue> {
    serde_json::from_str(text).map_err(|e| thrown(&SandwichError::Request { reason: e.to_string() }))
}

fn impossible(error: draping::DrapingError) -> JsValue {
    thrown(&SandwichError::Value { field: error.field })
}

// ---- Draping ----------------------------------------------------------------

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
struct BodyInfo {
    id: Body,
    parameters: &'static [BodyParameter],
}

/// `BodyInfo[]`: the bodies with their dimensions, in the order to offer them.
#[wasm_bindgen]
pub fn draping_bodies() -> String {
    json(&BODIES.map(|id| BodyInfo { id, parameters: id.parameters() }))
}

/// A body of given dimensions. Keep it while only the net changes: what is known
/// about the body is worked out once.
#[wasm_bindgen]
pub struct DrapingBody {
    body: Body,
    dimensions: Vec<f64>,
    surface: Surface,
}

#[wasm_bindgen]
impl DrapingBody {
    #[wasm_bindgen(constructor)]
    pub fn new(body: &str, dimensions: Vec<f64>) -> Result<DrapingBody, JsValue> {
        let body: Body = parse(&json(&body))?;
        let surface = body.surface(&dimensions).map_err(impossible)?;
        Ok(DrapingBody { body, dimensions, surface })
    }

    /// Largest dimension, mm.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> f64 {
        self.surface.size()
    }

    /// `SpacingRange`: which mesh sizes are possible.
    pub fn spacing_range(&self) -> String {
        json(&SpacingRange::of(&self.surface))
    }

    /// The point in space of a start point.
    pub fn point(&self, u: f64, v: f64) -> Vec<f64> {
        self.surface.point(u, v).to_vec()
    }

    pub fn mesh(&self, steps: usize) -> DrapingBodyMesh {
        DrapingBodyMesh(self.surface.mesh(steps))
    }

    /// `DrapingInput` in; its body has to be this one.
    pub fn drape(&self, input: &str) -> Result<DrapedPly, JsValue> {
        let input: DrapingInput = parse(input)?;
        if input.body != self.body || input.dimensions != self.dimensions {
            return Err(thrown(&SandwichError::Request { reason: "the input is for another body".into() }));
        }
        let net = draping::drape(&input, &self.surface).map_err(impossible)?;
        Ok(DrapedPly { triangles: net.triangles(), yarns: net.yarns(net.yarn_step()), net })
    }

    /// `DrapingCell` of a cell of a net on this body, `null` without one.
    pub fn cell(&self, ply: &DrapedPly, index: usize) -> String {
        json(&(index < ply.net.len()).then(|| ply.net.describe(index, &self.surface)))
    }

    /// The cell at the start point (u, v) of a net on this body, if there is one.
    pub fn cell_at_start(&self, ply: &DrapedPly, u: f64, v: f64) -> Option<usize> {
        ply.net.nearest_cell(&self.surface.point(u, v))
    }
}

/// Triangles of the body.
#[wasm_bindgen]
pub struct DrapingBodyMesh(draping::BodyMesh);

#[wasm_bindgen]
impl DrapingBodyMesh {
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.0.positions.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn normals(&self) -> Vec<f32> {
        self.0.normals.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn indices(&self) -> Vec<u32> {
        self.0.indices.clone()
    }
}

/// A net with everything needed to draw it.
#[wasm_bindgen]
pub struct DrapedPly {
    net: DrapedNet,
    triangles: Triangles,
    yarns: Yarns,
}

#[wasm_bindgen]
impl DrapedPly {
    /// `DrapingFigures`.
    pub fn figures(&self) -> String {
        json(&self.net.figures())
    }

    /// x, y, z of each corner of the triangles.
    #[wasm_bindgen(getter)]
    pub fn positions(&self) -> Vec<f32> {
        self.triangles.positions.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn normals(&self) -> Vec<f32> {
        self.triangles.normals.clone()
    }

    /// x, y of each corner in the flat pattern, mm.
    #[wasm_bindgen(getter)]
    pub fn pattern(&self) -> Vec<f32> {
        self.triangles.pattern.clone()
    }

    /// The cell of each corner.
    #[wasm_bindgen(getter)]
    pub fn cells(&self) -> Vec<u32> {
        self.triangles.cells.clone()
    }

    /// Two ends of each piece of yarn, x, y, z each.
    #[wasm_bindgen(getter)]
    pub fn yarn_positions(&self) -> Vec<f32> {
        self.yarns.positions.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn yarn_pattern(&self) -> Vec<f32> {
        self.yarns.pattern.clone()
    }

    /// 1 for the pieces that belong to a yarn through the start point.
    #[wasm_bindgen(getter)]
    pub fn yarn_start(&self) -> Vec<u8> {
        self.yarns.start.clone()
    }

    /// Of each cell, degrees; NaN for the weft of a unidirectional ply.
    pub fn values(&self, quantity: &str) -> Result<Vec<f32>, JsValue> {
        Ok(match parse::<DrapingQuantity>(&json(&quantity))? {
            DrapingQuantity::Shear => self.net.shear(),
            DrapingQuantity::Warp => self.net.warp_deviation(),
            DrapingQuantity::Weft => self.net.weft_deviation(),
        }
        .to_vec())
    }

    /// Red, green, blue of each corner of the triangles.
    pub fn colors(&self, quantity: &str, limit: f64) -> Result<Vec<u8>, JsValue> {
        let colors = self.net.colors(parse(&json(&quantity))?, limit);
        Ok(self.triangles.cells.iter().flat_map(|c| colors[*c as usize]).collect())
    }

    /// The cell at a point of the flat pattern.
    pub fn find_cell(&self, x: f64, y: f64) -> Option<usize> {
        self.net.find_cell(x, y)
    }

    /// `RawData`.
    pub fn raw(&self) -> String {
        json(&draping::raw_data("draping", &self.net, &RawOptions::default()))
    }
}

// ---- Sandwich ---------------------------------------------------------------

/// What an input form needs to know.
#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
struct SandwichInfo {
    defaults: SandwichInput,
    ranges: BTreeMap<&'static str, sandwich::Range>,
    /// Values to fill in for typical cores.
    templates: Vec<SandwichTemplate>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, export_to = "../../../web/src/lib/generated/"))]
struct SandwichTemplate {
    id: &'static str,
    values: BTreeMap<&'static str, f64>,
}

/// `SandwichInfo`.
#[wasm_bindgen]
pub fn sandwich_info() -> String {
    json(&SandwichInfo {
        defaults: SandwichInput::default(),
        ranges: SANDWICH_VALUES.iter().map(|v| (v.name, v.range)).collect(),
        templates: CORE_TEMPLATES.iter().map(|t| SandwichTemplate { id: t.id, values: t.values.into() }).collect(),
    })
}

/// `SandwichRequest` in. Takes from a tenth of a second to a minute.
#[wasm_bindgen]
pub fn calculate_sandwich(request: &str, progress: Option<ProgressCallback>) -> Result<SandwichResult, JsValue> {
    let request: SandwichRequest = parse(request)?;
    let solution = sandwich::calculate(&request, &mut |done| match &progress {
        Some(callback) => callback.call(&JsValue::NULL, done).as_bool() != Some(false),
        None => true,
    })
    .map_err(|e| thrown(&e))?;
    Ok(SandwichResult { request, solution })
}

#[wasm_bindgen]
pub struct SandwichResult {
    request: SandwichRequest,
    solution: SandwichSolution,
}

#[wasm_bindgen]
impl SandwichResult {
    /// `SandwichSummary`.
    pub fn summary(&self) -> String {
        json(&self.solution.summary)
    }

    /// Grid lines of the fields, the origin in the middle.
    #[wasm_bindgen(getter)]
    pub fn x(&self) -> Vec<f64> {
        self.solution.x.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn y(&self) -> Vec<f64> {
        self.solution.y.clone()
    }

    /// Smallest reserve factors of the lower face (0), the core (1) or the upper
    /// face (2) in the fields between the lines, `(x.length - 1) * (y.length - 1)`
    /// of them, y first. Infinite where nothing is loaded, NaN where nothing was
    /// checked.
    pub fn field(&self, part: usize) -> Vec<f64> {
        self.solution.fields.get(part).cloned().unwrap_or_default()
    }

    /// Nodes, x, y, z each; z = 0 in the middle of the core layers.
    #[wasm_bindgen(getter)]
    pub fn nodes(&self) -> Vec<f64> {
        self.solution.output.raw.nodes.clone()
    }

    /// 20 nodes of each element.
    #[wasm_bindgen(getter)]
    pub fn elements(&self) -> Vec<u32> {
        self.solution.output.raw.elements.clone()
    }

    /// Of each node, x, y, z.
    #[wasm_bindgen(getter)]
    pub fn displacement(&self) -> Vec<f64> {
        self.solution.output.raw.displacement.clone()
    }

    /// What the supports put on each node.
    #[wasm_bindgen(getter)]
    pub fn reaction(&self) -> Vec<f64> {
        self.solution.output.raw.reaction.clone()
    }

    /// Displacements on the grid, x, y, z of each point, y first: of the lower
    /// side (0), the middle (1) or the upper side (2). Without a mode those under
    /// the loads across the plate; a mode has 1 as its largest displacement.
    pub fn surface(&self, level: usize, mode: Option<usize>) -> Vec<f64> {
        let out = &self.solution.output;
        match mode {
            None => Some(&out.displacement),
            Some(m) => out.modes.get(m),
        }
        .and_then(|all| all.chunks_exact((all.len() / 3).max(1)).nth(level))
        .map(<[f64]>::to_vec)
        .unwrap_or_default()
    }

    /// `RawData`; `RawOptions` in.
    pub fn raw(&self, options: &str) -> Result<String, JsValue> {
        Ok(json(&sandwich::raw_data("sandwich", &self.request, &self.solution, &parse(options)?)))
    }
}
