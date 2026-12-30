/// <reference lib="webworker" />
// The worker of draping and sandwich panels. Each of the two clients
// (lib/modules/client.ts) starts one of its own, so that a net follows the
// pointer while a sandwich is calculated.

import init, * as core from "../modules-pkg/elamx_modules_wasm.js";
import { coreModule, fetchCore } from "../lib/core/coreBinary";
import { createEvaluator, toModuleError } from "../lib/modules/evaluate";
import type { ModuleRequest, ModuleResponse } from "../lib/modules/protocol";

const scope = self as unknown as DedicatedWorkerGlobalScope;
const ready = fetchCore("modules")
  .then(coreModule)
  .then((module_or_path) => init({ module_or_path }))
  .then(() => createEvaluator(core));

function post(message: ModuleResponse, transfer: Transferable[] = []) {
  scope.postMessage(message, transfer);
}

/** The buffers of all arrays in an answer: handed over rather than copied. */
function buffersOf(value: unknown, found: Transferable[] = []): Transferable[] {
  if (ArrayBuffer.isView(value)) found.push(value.buffer as ArrayBuffer);
  else if (Array.isArray(value)) {
    // Lists of numbers can be long and hold no buffers
    if (typeof value[0] === "object") for (const item of value) buffersOf(item, found);
  } else if (value !== null && typeof value === "object") for (const item of Object.values(value)) buffersOf(item, found);
  return found;
}

scope.onmessage = async ({ data: { id, fn, args } }: MessageEvent<ModuleRequest>) => {
  try {
    const evaluate = await ready;
    const value = evaluate(fn, args, (done) => post({ type: "progress", id, done }));
    post({ type: "done", id, value }, buffersOf(value));
  } catch (error) {
    const { reason, message } = toModuleError(error);
    post({ type: "error", id, error: reason, message });
  }
};
