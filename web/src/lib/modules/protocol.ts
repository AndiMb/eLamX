// What draping and sandwich panels exchange with their worker.
//
// They live in a WebAssembly module of their own (elamx-core/wasm-modules),
// loaded when one of them is first used. A call says everything it needs - the
// whole input, not "the net from before" - so a worker can be ended at any time;
// that it keeps the last results to answer a second question about them quickly
// is its own business.

import type { BodyInfo } from "../generated/BodyInfo";
import type { Body } from "../generated/Body";
import type { DrapingCell } from "../generated/DrapingCell";
import type { DrapingFigures } from "../generated/DrapingFigures";
import type { DrapingInput } from "../generated/DrapingInput";
import type { DrapingQuantity } from "../generated/DrapingQuantity";
import type { RawData } from "../generated/RawData";
import type { RawOptions } from "../generated/RawOptions";
import type { SandwichError } from "../generated/SandwichError";
import type { SandwichInfo } from "../generated/SandwichInfo";
import type { SandwichRequest } from "../generated/SandwichRequest";
import type { SandwichSummary } from "../generated/SandwichSummary";
import type { SpacingRange } from "../generated/SpacingRange";

/** A body to draw, and what its size allows. mm throughout. */
export interface DrapingBodyData {
  /** x, y, z of each point. */
  positions: Float32Array;
  normals: Float32Array;
  /** Three points to a triangle. */
  indices: Uint32Array;
  size: number;
}

/** A net to draw: plain triangles, three corners each, in space and flat. */
export interface DrapedNetData {
  figures: DrapingFigures;
  /** The mesh size it has, and what this body allows. */
  spacing: number;
  range: SpacingRange;
  /** Warp direction and the direction across, mm. */
  patternSize: [number, number];
  /** x, y, z of each corner. */
  positions: Float32Array;
  normals: Float32Array;
  /** x, y of each corner in the flat pattern. */
  pattern: Float32Array;
  /** The cell each corner belongs to. */
  cells: Uint32Array;
  /** Red, green, blue of each corner, for the quantity asked for. */
  colors: Uint8Array;
  /** Pieces of yarn, two ends each: x, y, z and flat x, y. */
  yarnPositions: Float32Array;
  yarnPattern: Float32Array;
  /** 1 for a piece of a yarn through the start point. */
  yarnStart: Uint8Array;
}

/** Which mesh size: the one of the input - 0 is the usual one, and outside of what
 *  the body allows its limit - or one of twice that, while something is dragged. */
export type DrapingFineness = "fine" | "coarse";

/** What the colours show. `limit`: the locking angle for `shear`, the end of the
 *  scale to both sides for `warp` and `weft`; degrees. */
export interface DrapingColors {
  quantity: DrapingQuantity;
  limit: number;
}

/** Results of a sandwich. The arrays on the grid run over y first. */
export interface SandwichData {
  summary: SandwichSummary;
  /** Grid lines, the origin in the middle. */
  x: Float64Array;
  y: Float64Array;
  /** Smallest reserve factors of the lower face, the core and the upper face in
   *  the fields between the lines, (x.length - 1) * (y.length - 1) each. Infinite
   *  where nothing is loaded, NaN where nothing was checked. */
  fields: [Float64Array, Float64Array, Float64Array];
  /** Displacements at the crossings of the lines, x, y, z each, of the lower
   *  side, the middle and the upper side, under the loads across the plate. */
  displacement: [Float64Array, Float64Array, Float64Array];
  /** The same for each buckling mode, in the order of `summary.eigenvalues`; the
   *  largest displacement is 1. */
  modes: [Float64Array, Float64Array, Float64Array][];
}

/** Everything a worker can be asked, with its answer. */
export interface ModuleCalls {
  /** The bodies with their dimensions, limits and starting values. */
  bodies: { args: []; result: BodyInfo[] };
  body: { args: [body: Body, dimensions: number[]]; result: DrapingBodyData };
  drape: { args: [input: DrapingInput, colors: DrapingColors, fineness: DrapingFineness]; result: DrapedNetData };
  /** New colours for a net already drawn. */
  colors: { args: [input: DrapingInput, colors: DrapingColors, fineness: DrapingFineness]; result: Uint8Array };
  /** Everything about one cell; `coordinates` can become the start point. */
  cell: { args: [input: DrapingInput, index: number, fineness: DrapingFineness]; result: DrapingCell | null };
  /** The cell at a point of the flat pattern. */
  cellAt: { args: [input: DrapingInput, x: number, y: number, fineness: DrapingFineness]; result: DrapingCell | null };
  /** The cell at a place on the body, given like a start point. */
  cellNear: { args: [input: DrapingInput, u: number, v: number, fineness: DrapingFineness]; result: DrapingCell | null };
  drapingRaw: { args: [input: DrapingInput]; result: RawData };
  /** Starting values, limits and typical cores for the input form. */
  sandwichInfo: { args: []; result: SandwichInfo };
  /** The one that takes long, and reports progress. */
  sandwich: { args: [request: SandwichRequest]; result: SandwichData };
  sandwichRaw: { args: [request: SandwichRequest, options: RawOptions]; result: RawData };
}

export type ModuleFn = keyof ModuleCalls;

export type ModuleRequest = { id: number; fn: ModuleFn; args: unknown[] };

export type ModuleResponse =
  | { type: "progress"; id: number; done: number }
  | { type: "done"; id: number; value: unknown }
  /** `error` is the core's reason, or null when it failed internally. */
  | { type: "error"; id: number; error: SandwichError | null; message: string };

/** A calculation that gave no result. `reason` says why in a form that can be
 *  translated; drapings use `{ code: "value", field }` for an impossible number.
 *  It is null when the module itself failed. */
export class ModuleError extends Error {
  readonly reason: SandwichError | null;

  constructor(reason: SandwichError | null, message: string) {
    super(message);
    this.name = "ModuleError";
    this.reason = reason;
  }
}
