// The quantities along a cutout's edge, and their extremes.
import type { MessageKey } from "../i18n";
import type { CutoutInputDto, CutoutPointDto, CutoutShapeId } from "./types";

/** What the mapping of the edge leaves of a zero, as a fraction of the column's
 *  largest value: 1e-7 at a circle under n_x = 1. */
export const EDGE_NOISE = 1e-6;

/** What the two sizes are, in eLamX's words: the full size of the hole, which
 *  its notch strength takes them for. The edge stresses do not depend on it. */
export const CUTOUT_SIZES = {
  circular: ["strength.cutout.diameter", "strength.cutout.diameter"],
  elliptical: ["strength.cutout.lengthX", "strength.cutout.lengthY"],
  square: ["strength.cutout.length", "strength.cutout.length"],
  rectangular: ["strength.cutout.length", "strength.cutout.depth"],
} as const satisfies Record<CutoutShapeId, readonly [MessageKey, MessageKey]>;

/** In eLamX's order: the resultants, then the two along the edge itself. The
 *  latter come first here, because they are what the edge is judged by. */
export const CUTOUT_QUANTITIES = [
  { id: "n_theta", base: "n", sub: "α", unit: "N/mm" },
  { id: "m_theta", base: "m", sub: "α", unit: "N" },
  { id: "n_x", base: "n", sub: "x", unit: "N/mm" },
  { id: "n_y", base: "n", sub: "y", unit: "N/mm" },
  { id: "n_xy", base: "n", sub: "xy", unit: "N/mm" },
  { id: "m_x", base: "m", sub: "x", unit: "N" },
  { id: "m_y", base: "m", sub: "y", unit: "N" },
  { id: "m_xy", base: "m", sub: "xy", unit: "N" },
] as const satisfies readonly { id: keyof CutoutPointDto; base: string; sub: string; unit: string }[];

export type CutoutQuantity = (typeof CUTOUT_QUANTITIES)[number]["id"];

export interface Extreme {
  value: number;
  alpha: number;
}

/** Smallest and largest value of a quantity along the edge and where they
 *  are, or null where one of the points has no number. */
export function cutoutExtremes(
  points: readonly CutoutPointDto[],
  quantity: CutoutQuantity,
): { min: Extreme; max: Extreme } | null {
  if (points.length === 0) return null;
  let min: Extreme = { value: Infinity, alpha: 0 };
  let max: Extreme = { value: -Infinity, alpha: 0 };
  for (const point of points) {
    // JSON has no NaN: the core's one arrives as null.
    const value = point[quantity] as number | null;
    if (value === null || !Number.isFinite(value)) return null;
    if (value < min.value) min = { value, alpha: point.alpha };
    if (value > max.value) max = { value, alpha: point.alpha };
  }
  return { min, max };
}

/** The larger of the two in magnitude: where the laminate gives first. */
export function peakOf({ min, max }: { min: Extreme; max: Extreme }): Extreme {
  return Math.abs(min.value) > Math.abs(max.value) ? min : max;
}

/** The largest load along the edge of what was applied, forces or moments. An
 *  unsymmetric laminate answers a force with a moment at the edge and the
 *  other way round. Null where one cannot be determined. */
export function cutoutPeaks(points: readonly CutoutPointDto[], input: CutoutInputDto) {
  const forces = [input.n_x, input.n_y, input.n_xy].some((v) => v !== 0);
  const moments = [input.m_x, input.m_y, input.m_xy].some((v) => v !== 0);
  const shown = CUTOUT_QUANTITIES.slice(0, 2).filter((q) => (q.id === "n_theta" ? forces : moments));
  const peaks: { quantity: (typeof shown)[number]; peak: Extreme }[] = [];
  for (const quantity of shown) {
    const extremes = cutoutExtremes(points, quantity.id);
    if (!extremes) return null;
    peaks.push({ quantity, peak: peakOf(extremes) });
  }
  return peaks;
}

export function isUnloaded(input: CutoutInputDto): boolean {
  return [input.n_x, input.n_y, input.n_xy, input.m_x, input.m_y, input.m_xy].every((v) => v === 0);
}
