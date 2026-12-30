// Answers module calls with the WebAssembly module: in the worker, and in this
// thread where there is none (tests).

import type * as Core from "../../modules-pkg/elamx_modules_wasm.js";
import type { DrapingInput } from "../generated/DrapingInput";
import type { SpacingRange } from "../generated/SpacingRange";
import type { SandwichError } from "../generated/SandwichError";
import type { SandwichRequest } from "../generated/SandwichRequest";
import { ModuleError, type DrapingFineness, type ModuleCalls, type ModuleFn } from "./protocol";

/** Two plies compared on a body, and the two from before while one is dragged. */
const KEPT_PLIES = 4;
const KEPT_BODIES = 2;
/** Cells each way of a body to draw. */
const BODY_STEPS = 48;

interface Freeable {
  free(): void;
}

/** The last few results by their input; the oldest are given back to the module. */
class Kept<T extends Freeable> {
  private readonly entries = new Map<string, T>();
  private readonly size: number;

  constructor(size: number) {
    this.size = size;
  }

  get(key: string, make: () => T): T {
    let value = this.entries.get(key);
    // Again at the end: a Map keeps the order of insertion
    if (value !== undefined) this.entries.delete(key);
    else value = make();
    this.entries.set(key, value);
    for (const [oldest, dropped] of this.entries) {
      if (this.entries.size <= this.size) break;
      this.entries.delete(oldest);
      dropped.free();
    }
    return value;
  }

  clear() {
    for (const value of this.entries.values()) value.free();
    this.entries.clear();
  }
}

/** The module throws its reasons as JSON; everything else is a failure of it. */
export function toModuleError(error: unknown): ModuleError {
  if (typeof error === "string") {
    try {
      const reason = JSON.parse(error) as SandwichError;
      return new ModuleError(reason, error);
    } catch {
      return new ModuleError(null, error);
    }
  }
  return new ModuleError(null, error instanceof Error ? error.message : String(error));
}

function extentOf(points: Float32Array): [number, number] {
  const low = [Infinity, Infinity];
  const high = [-Infinity, -Infinity];
  points.forEach((value, i) => {
    low[i % 2] = Math.min(low[i % 2], value);
    high[i % 2] = Math.max(high[i % 2], value);
  });
  return [high[0] - low[0], high[1] - low[1]];
}

type Handlers = {
  [F in ModuleFn]: (...args: ModuleCalls[F]["args"]) => ModuleCalls[F]["result"];
};

export type Evaluate = (fn: ModuleFn, args: unknown[], onProgress?: (done: number) => void) => unknown;

export function createEvaluator(core: typeof Core): Evaluate {
  const bodies = new Kept<Core.DrapingBody>(KEPT_BODIES);
  const plies = new Kept<Core.DrapedPly>(KEPT_PLIES);
  // One only: a fine one takes some tens of megabytes
  const sandwiches = new Kept<Core.SandwichResult>(1);
  let progress: ((done: number) => void) | undefined;

  const bodyOf = (body: string, dimensions: number[]) =>
    bodies.get(JSON.stringify([body, dimensions]), () => new core.DrapingBody(body, new Float64Array(dimensions)));
  const rangeOf = (input: DrapingInput): SpacingRange => JSON.parse(bodyOf(input.body, input.dimensions).spacing_range());
  const spacingOf = (input: DrapingInput, fineness: DrapingFineness) => {
    const { minimum, maximum, initial } = rangeOf(input);
    const wanted = (input.spacing || initial) * (fineness === "coarse" ? 2 : 1);
    return Math.min(maximum, Math.max(minimum, wanted));
  };
  const plyOf = (input: DrapingInput, fineness: DrapingFineness = "fine") => {
    const json = JSON.stringify({ ...input, spacing: spacingOf(input, fineness) });
    return plies.get(json, () => bodyOf(input.body, input.dimensions).drape(json));
  };
  const sandwichOf = (request: SandwichRequest) => {
    const json = JSON.stringify(request);
    return sandwiches.get(json, () => {
      // Before and not after the calculation, which needs the memory itself
      sandwiches.clear();
      return core.calculate_sandwich(json, (done) => progress?.(done));
    });
  };
  const cellOf = (input: DrapingInput, index: number, fineness: DrapingFineness) =>
    JSON.parse(bodyOf(input.body, input.dimensions).cell(plyOf(input, fineness), index));

  const handlers: Handlers = {
    bodies: () => JSON.parse(core.draping_bodies()),
    body: (id, dimensions) => {
      const body = bodyOf(id, dimensions);
      const mesh = body.mesh(BODY_STEPS);
      const data = {
        positions: mesh.positions,
        normals: mesh.normals,
        indices: mesh.indices,
        size: body.size,
      };
      mesh.free();
      return data;
    },
    drape: (input, colors, fineness) => {
      const ply = plyOf(input, fineness);
      return {
        spacing: spacingOf(input, fineness),
        range: rangeOf(input),
        patternSize: extentOf(ply.pattern),
        figures: JSON.parse(ply.figures()),
        positions: ply.positions,
        normals: ply.normals,
        pattern: ply.pattern,
        cells: ply.cells,
        colors: ply.colors(colors.quantity, colors.limit),
        yarnPositions: ply.yarn_positions,
        yarnPattern: ply.yarn_pattern,
        yarnStart: ply.yarn_start,
      };
    },
    colors: (input, colors, fineness) => plyOf(input, fineness).colors(colors.quantity, colors.limit),
    cell: cellOf,
    cellAt: (input, x, y, fineness) => {
      const index = plyOf(input, fineness).find_cell(x, y);
      return index === undefined ? null : cellOf(input, index, fineness);
    },
    cellNear: (input, u, v, fineness) => {
      const index = bodyOf(input.body, input.dimensions).cell_at_start(plyOf(input, fineness), u, v);
      return index === undefined ? null : cellOf(input, index, fineness);
    },
    drapingRaw: (input) => JSON.parse(plyOf(input).raw()),
    sandwichInfo: () => JSON.parse(core.sandwich_info()),
    sandwich: (request) => {
      const result = sandwichOf(request);
      const summary: ModuleCalls["sandwich"]["result"]["summary"] = JSON.parse(result.summary());
      return {
        summary,
        x: result.x,
        y: result.y,
        fields: [result.field(0), result.field(1), result.field(2)],
        displacement: [result.surface(0), result.surface(1), result.surface(2)],
        modes: summary.eigenvalues.map((_, m) => [result.surface(0, m), result.surface(1, m), result.surface(2, m)]),
      };
    },
    sandwichRaw: (request, options) => JSON.parse(sandwichOf(request).raw(JSON.stringify(options))),
  };

  return (fn, args, onProgress) => {
    progress = onProgress;
    try {
      return (handlers[fn] as (...args: unknown[]) => unknown)(...args);
    } finally {
      progress = undefined;
    }
  };
}
