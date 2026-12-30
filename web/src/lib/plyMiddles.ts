// The middles of the plies come from a calculation of their own (N4: the core
// computes them); here they are put beside the surfaces. The page and the
// report both do it here, so that they judge the same places.
import type { MidPly } from "./generated/MidPly";
import type { LayerResultDto } from "./types";

export function withMiddles<T extends LayerResultDto>(layers: T[], middles: readonly { middle?: MidPly }[]): T[] {
  if (middles.length !== layers.length) return layers;
  return layers.map((layer, i) => {
    const { middle } = middles[i];
    return middle ? { ...layer, middle, failed: layer.failed || middle.rr.minimal_reserve_factor < 1 } : layer;
  });
}
