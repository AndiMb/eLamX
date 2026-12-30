// How a reserve factor is shown (F2.2): as the reserve factor RF itself, as
// its inverse IRF = 1/RF (the "exposure" some codes and FE tools report), or
// as the margin of safety MoS = RF - 1.
//
// Pure presentation (N4): the core computes reserve factors and only reserve
// factors; these functions re-express them. Which ply or criterion governs is
// decided on the RF and never on the displayed value, so switching the metric
// can change the numbers but not the answer.

import type { MessageKey } from "../i18n";
import type { LayerResultDto, ReserveFactorDto } from "./types";

export type FailureMetric = "rf" | "irf" | "mos";

export const FAILURE_METRICS: readonly FailureMetric[] = ["rf", "irf", "mos"];

/** The reserve factor `rf` in metric `m`. An infinite reserve (no load in any
 *  evaluated direction) is IRF 0 and MoS infinity. */
export function toMetric(rf: number, m: FailureMetric): number {
  switch (m) {
    case "rf":
      return rf;
    case "irf":
      return rf === Infinity ? 0 : 1 / rf;
    case "mos":
      return rf - 1;
  }
}

/** Where the metric crosses from holding to failing: RF 1, IRF 1, MoS 0. */
export function metricLimit(m: FailureMetric): number {
  return m === "mos" ? 0 : 1;
}

/** Whether a value of metric `m` means failure. IRF grows with the load, the
 *  other two shrink - so the comparison turns round, and it is decided here
 *  once rather than at every display. Exactly at the limit holds, as RF 1
 *  does in the core's own `failed` flag. */
export function isFailing(value: number, m: FailureMetric): boolean {
  return m === "irf" ? value > 1 : value < metricLimit(m);
}

/** Whether a larger value of the metric is the safer one. */
export function higherIsSafer(m: FailureMetric): boolean {
  return m !== "irf";
}

export const METRIC_LABEL_KEYS: Record<FailureMetric, MessageKey> = {
  rf: "metric.rf",
  irf: "metric.irf",
  mos: "metric.mos",
};

/** The one-word name of the extreme a panel reports: "min. RF", "max. IRF". */
export const METRIC_GOVERNING_KEYS: Record<FailureMetric, MessageKey> = {
  rf: "metric.governing.rf",
  irf: "metric.governing.irf",
  mos: "metric.governing.mos",
};

export const PLACE_KEYS = { upper: "common.top", middle: "strength.middle.side", lower: "common.bottom" } as const;

/** Whether `a` governs over `b`. A reserve that is not a number governs only
 *  where there is nothing else to say. */
const governs = (a: number, b: number) => a < b || (Number.isNaN(b) && !Number.isNaN(a));

/** Where a ply is governed: the smaller reserve factor of its surfaces, the
 *  lower one on a tie (the order the core scans them in). With its middle
 *  calculated that counts too; the core then goes from the top to the bottom. */
export function governingSurface(layer: LayerResultDto): {
  position: "lower" | "middle" | "upper";
  rf: ReserveFactorDto;
  criterion: string;
  level?: number;
} {
  const { middle } = layer;
  if (middle) {
    return [
      { position: "upper" as const, rf: layer.rr_upper, criterion: layer.governing_upper, level: layer.level_upper },
      { position: "middle" as const, rf: middle.rr, criterion: middle.governing, level: middle.level },
      { position: "lower" as const, rf: layer.rr_lower, criterion: layer.governing_lower, level: layer.level_lower },
    ].reduce((worst, place) => (governs(place.rf.minimal_reserve_factor, worst.rf.minimal_reserve_factor) ? place : worst));
  }
  return governs(layer.rr_upper.minimal_reserve_factor, layer.rr_lower.minimal_reserve_factor)
    ? { position: "upper", rf: layer.rr_upper, criterion: layer.governing_upper, level: layer.level_upper }
    : { position: "lower", rf: layer.rr_lower, criterion: layer.governing_lower, level: layer.level_lower };
}

/** Index of the ply that governs the laminate - the smallest reserve factor
 *  over all plies and their places, the first on a tie - or -1 for none,
 *  which is also the answer where no reserve factor is known. */
export function criticalLayerIndex(layers: readonly LayerResultDto[]): number {
  let index = -1;
  let minimal = NaN;
  layers.forEach((layer, i) => {
    const rf = governingSurface(layer).rf.minimal_reserve_factor;
    if (!Number.isNaN(rf) && (index < 0 || governs(rf, minimal))) {
      index = i;
      minimal = rf;
    }
  });
  return index;
}

/** The ply to mark as the governing one, or -1: without a load every ply
 *  holds alike, and none of them governs. */
export function markedLayerIndex(layers: readonly LayerResultDto[]): number {
  const index = criticalLayerIndex(layers);
  return index >= 0 && governingSurface(layers[index]).rf.minimal_reserve_factor === Infinity ? -1 : index;
}
