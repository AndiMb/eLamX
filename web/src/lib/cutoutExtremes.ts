// The quantities along a cutout's edge, and their extremes.
import type { CutoutInputDto, CutoutPointDto } from "./types";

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

export function isUnloaded(input: CutoutInputDto): boolean {
  return [input.n_x, input.n_y, input.n_xy, input.m_x, input.m_y, input.m_xy].every((v) => v === 0);
}
