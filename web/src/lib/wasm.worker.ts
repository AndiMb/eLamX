/// <reference lib="webworker" />
// The calculation core, off the main thread.
//
// Everything here is one `init()` and a dispatch table: the worker owns the
// wasm instance and answers `{ id, fn, arg }` with `{ id, ok, value }`. It has
// no state of its own beyond the module, because every entry point takes a
// complete request as JSON and returns a complete response as JSON.
import init, * as elamx from "../wasm-pkg/elamx_wasm.js";
import { coreModule } from "./core/coreBinary";

/** The entry points the app calls. Anything else is rejected by name rather
 *  than indexed blindly into the module. */
const ENTRY_POINTS = [
  "compute_clt",
  "compute_angle_sweep",
  "compute_buckling",
  "compute_buckling_surface",
  "compute_deformation",
  "compute_deformation_field",
  "compute_vibration",
  "compute_vibration_surface",
  "compute_spring_in",
  "compute_cutout",
  "optimize",
  "compute_failure_envelope",
  "compute_laminate_envelope",
  "compute_last_ply_failure",
  "compute_pressure_vessel",
  "resolve_micromechanics",
  "import_elamx",
  "import_elamxb",
  "export_elamx",
  "export_solver_deck",
  "compute_carpet_plot",
  "compute_layer_stiffness",
  "check_stacking_rules",
  "compute_laminate_envelope_ray",
] as const;

export type WasmEntryPoint = (typeof ENTRY_POINTS)[number];

export interface WasmRequest {
  id: number;
  fn: WasmEntryPoint;
  /** Arguments in order; every entry point takes a JSON string first, and
   *  `compute_angle_sweep` a number second. */
  args: (string | number)[];
}

/** The first message: the file with the core. The page loads it, together with
 *  the program, instead of the worker once that is running - see wasm.ts. */
export interface WasmCore {
  core: ArrayBuffer;
}

export type WasmResponse =
  | { id: number; ok: true; value: string }
  /** `trapped`: the module itself failed - a Rust panic or an out-of-bounds
   *  access - rather than the core refusing the input. The instance's memory
   *  is in whatever state the trap left it, so the client replaces the
   *  worker instead of sending it anything more. */
  | { id: number; ok: false; error: string; trapped: boolean };

let receive: (core: ArrayBuffer) => void;
const ready = new Promise<ArrayBuffer>((resolve) => (receive = resolve))
  .then(coreModule)
  .then((module_or_path) => init({ module_or_path }))
  .then(() => elamx);
// Every call that waits for it reports the failure; this only keeps one
// nobody waited for from being called unhandled.
ready.catch(() => {});

const scope = self as unknown as DedicatedWorkerGlobalScope;

scope.onmessage = async (event: MessageEvent<WasmRequest | WasmCore>) => {
  if ("core" in event.data) {
    receive(event.data.core);
    return;
  }
  const { id, fn, args } = event.data;
  try {
    if (!(ENTRY_POINTS as readonly string[]).includes(fn)) {
      throw new Error(`unknown entry point '${fn}'`);
    }
    const mod = await ready;
    const call = mod[fn] as (...a: (string | number)[]) => string;
    scope.postMessage({ id, ok: true, value: call(...args) } satisfies WasmResponse);
  } catch (error) {
    // The core rejects with a plain string (`JsValue::from_str`), and the
    // error atoms show it verbatim - so flatten to a string here rather than
    // letting structured cloning decide what an Error survives as.
    const trapped = error instanceof WebAssembly.RuntimeError;
    const message = error instanceof Error ? error.message : String(error);
    scope.postMessage({
      id,
      ok: false,
      error: trapped ? `the calculation core failed internally (${message})` : message,
      trapped,
    } satisfies WasmResponse);
  }
};
