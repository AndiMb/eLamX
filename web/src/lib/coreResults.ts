// Reading the core's answers that hold reserve factors.
//
// JSON has neither infinity nor NaN, and the core writes both as `null`. They
// are opposites: an unloaded ply has an infinite reserve factor, a ply whose
// criterion cannot be evaluated has none at all, and only the latter carries a
// `note`. To JavaScript `null` is smaller than 1, so an unloaded ply would be
// shown as failed. Without an answer that caution is right, and `null` stays.

import type { LayerResultDto, ReserveFactorDto } from "./types";

function restore(rf: ReserveFactorDto) {
  if (rf.minimal_reserve_factor === null && !rf.note) rf.minimal_reserve_factor = Infinity;
}

function restoreLayers(layers: LayerResultDto[] | undefined) {
  for (const layer of layers ?? []) {
    restore(layer.rr_lower);
    restore(layer.rr_upper);
    for (const by of layer.by_criterion ?? []) {
      restore(by.rr_lower);
      restore(by.rr_upper);
    }
  }
}

/** `JSON.parse` for a laminate analysis, a pressure vessel or a last ply
 *  failure analysis. Anything else passes through unchanged. */
export function parseCoreResult<T>(json: string): T {
  const result = JSON.parse(json);
  restoreLayers(result?.layer_results);
  for (const step of result?.iterations ?? []) restoreLayers(step.layer_results);
  return result as T;
}
