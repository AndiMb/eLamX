// The middle of a ply always counts (./strengthVerdict). The tables and charts
// of the plies show it when it is asked for, and when it is the worst place of
// all plies: the page and the report both decide that here.
import { governingSurface, markedLayerIndex, METRIC_LABEL_KEYS, toMetric, type FailureMetric } from "./failureMetric";
import type { useT } from "../i18n";
import type { LayerResultDto } from "./types";

/** The ply whose middle is worse than every surface, if there is one. */
function worstMiddle(layers: readonly LayerResultDto[]): LayerResultDto | null {
  const worst = layers[markedLayerIndex(layers)];
  return worst && governingSurface(worst).position === "middle" ? worst : null;
}

/** What is to be said where the middles were not asked for: which one is worse
 *  than all that the table would show, and its value. */
export function worstMiddleNote(
  layers: readonly LayerResultDto[],
  { t, metric, format }: { t: ReturnType<typeof useT>; metric: FailureMetric; format: (value: number) => string },
): string | null {
  const worst = worstMiddle(layers);
  if (!worst) return null;
  const value = toMetric(governingSurface(worst).rf.minimal_reserve_factor, metric);
  return t("strength.middle.worst", { nr: worst.layer_number, metric: t(METRIC_LABEL_KEYS[metric]), value: format(value) });
}

export function shownPlaces(layers: LayerResultDto[], asked: boolean): LayerResultDto[] {
  if (asked || worstMiddle(layers)) return layers;
  return layers.map((layer) => ({ ...layer, middle: undefined }));
}
