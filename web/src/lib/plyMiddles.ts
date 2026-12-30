// The middle of a ply always counts (./strengthVerdict). The tables and charts
// of the plies show it when it is asked for, and when it governs: the page and
// the report both decide that here.
import type { StrengthVerdict } from "./strengthVerdict";
import type { LayerResultDto } from "./types";

export function shownPlaces(layers: LayerResultDto[], verdict: StrengthVerdict, asked: boolean): LayerResultDto[] {
  if (asked || ("place" in verdict && verdict.place === "middle")) return layers;
  return layers.map((layer) => ({ ...layer, middle: undefined }));
}
