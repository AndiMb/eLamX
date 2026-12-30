// The messages between the app and the batch worker (workers/batch.worker.ts).
//
// Apart from both, so that the worker and the client can share them without the
// client importing the worker or the worker importing the client.

import type { PointResult, PointTask } from "./study/evaluate";

/** What a batch worker is asked to do.
 *
 *  `points` is a study: every point evaluated in turn and streamed back as it
 *  is done, so a plot can grow while the rest is still computing. `call` is a
 *  single long core call: the optimisation, which reports how far it is with the
 *  best stack so far, or its raw data, for which it runs again in silence. */
export type BatchJob =
  | { kind: "points"; points: PointTask[] }
  | { kind: "call"; fn: "optimize" | "compute_raw" | "compute_buckling_accuracy"; args: string[] };

export type BatchCall = Extract<BatchJob, { kind: "call" }>;

/** Runs a `call` job on a core - the worker's, or this thread's without one. */
export function runBatchCall(
  core: Pick<typeof import("../wasm-pkg/elamx_wasm.js"), "optimize" | "compute_raw" | "compute_buckling_accuracy">,
  { fn, args }: BatchCall,
  onState?: (state: string) => void,
): string {
  switch (fn) {
    case "optimize":
      return core.optimize(args[0], onState);
    case "compute_raw":
      return core.compute_raw(args[0], args[1], args[2]);
    case "compute_buckling_accuracy":
      return core.compute_buckling_accuracy(args[0]);
    default:
      throw new Error(`unknown batch call '${String(fn)}'`);
  }
}

export type BatchRequest = { type: "run"; jobId: number; job: BatchJob };

export type BatchResponse =
  | { type: "progress"; jobId: number; done: number; total: number }
  /** `state` is the core's own progress report, as JSON. */
  | { type: "state"; jobId: number; state: string }
  | { type: "point"; jobId: number; index: number; value: PointResult }
  /** `value` is the answer of a `call` job; a `points` job has streamed its
   *  answers already. */
  | { type: "done"; jobId: number; value?: string }
  /** `fatal`: the module trapped, and the worker must not run another job. */
  | { type: "error"; jobId: number; message: string; fatal?: boolean };
