/// <reference lib="webworker" />
// The calculation core, off the main thread.
//
// Everything here is one `init()` and a dispatch table: the worker owns the
// wasm instance and answers `{ id, fn, arg }` with `{ id, ok, value }`. It has
// no state of its own beyond the module, because every entry point takes a
// complete request as JSON and returns a complete response as JSON.
import initStart, * as startCore from "../wasm-pkg/start/elamx_wasm.js";
import init, * as fullCore from "../wasm-pkg/elamx_wasm.js";
import { coreModule, START_CALLS, type MainPart } from "./core/coreBinary";

/** The entry points the app calls. Anything else is rejected by name rather
 *  than indexed blindly into the module. */
const ENTRY_POINTS = [
  "compute_clt",
  "compute_angle_sweep",
  "compute_buckling",
  "compute_buckling_surface",
  "compute_buckling_accuracy",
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
  "compute_raw",
  "compute_notch",
  "compute_bolted_joint",
  "compute_bonded_joint",
  "compute_profile",
  "compute_strength",
  "compute_load_cases",
  "compute_interlaminar_shear",
  "compute_corner_unfolding",
  "compute_tube",
  "compute_coupon_test",
  "compute_ply_thickness",
  "calibrate_notch_distance",
  "compute_first_ply_failure_stress",
  "profile_to_stiffener",
  "take_over_strength",
  "core_version",
] as const;

export type WasmEntryPoint = (typeof ENTRY_POINTS)[number];

export interface WasmRequest {
  id: number;
  fn: WasmEntryPoint;
  /** Arguments in order; nearly every entry point takes a JSON string first, and
   *  `compute_angle_sweep` a number second. */
  args: (string | number)[];
}

/** A file with the core. The page loads it, the first together with the
 *  program, instead of the worker once that is running - see wasm.ts. The part
 *  for the start comes first, the whole one before the first call for it. */
export interface WasmCore {
  core: ArrayBuffer;
  part: MainPart;
}

export type WasmResponse =
  | { id: number; ok: true; value: string }
  /** `trapped`: the module itself failed - a Rust panic or an out-of-bounds
   *  access - rather than the core refusing the input. The instance's memory
   *  is in whatever state the trap left it, so the client replaces the
   *  worker instead of sending it anything more. */
  | { id: number; ok: false; error: string; trapped: boolean };

const load = {
  start: (module_or_path: BufferSource) => initStart({ module_or_path }).then(() => startCore),
  full: (module_or_path: BufferSource) => init({ module_or_path }).then(() => fullCore),
};
const arrived = {} as Record<MainPart, (core: ArrayBuffer) => void>;
/** Settled once the part has arrived, which may be after a call for it. */
function loadedPart(part: MainPart): Promise<object> {
  const loaded = new Promise<ArrayBuffer>((resolve) => (arrived[part] = resolve)).then(coreModule).then(load[part]);
  // Every call that waits for it reports the failure; this only keeps one
  // nobody waited for from being called unhandled.
  loaded.catch(() => {});
  return loaded;
}
const loaded: Record<MainPart, Promise<object>> = { start: loadedPart("start"), full: loadedPart("full") };

const scope = self as unknown as DedicatedWorkerGlobalScope;

scope.onmessage = async (event: MessageEvent<WasmRequest | WasmCore>) => {
  if ("core" in event.data) {
    arrived[event.data.part](event.data.core);
    return;
  }
  const { id, fn, args } = event.data;
  try {
    if (!(ENTRY_POINTS as readonly string[]).includes(fn)) {
      throw new Error(`unknown entry point '${fn}'`);
    }
    const core = await loaded[START_CALLS.includes(fn) ? "start" : "full"];
    const call = (core as typeof fullCore)[fn] as (...a: (string | number)[]) => string;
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
