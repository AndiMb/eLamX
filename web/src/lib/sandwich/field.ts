// The results on the finite elements' grid, for a picture on an even one.
import type { SandwichData } from "../modules/protocol";

/** Points along the longer side. */
const SAMPLES = 61;

export interface PlateGrid {
  /** Places from the lower left corner, mm. */
  x: number[];
  y: number[];
}

export function evenGrid({ x, y }: Pick<SandwichData, "x" | "y">): PlateGrid {
  const [length, width] = [x[x.length - 1] - x[0], y[y.length - 1] - y[0]];
  const steps = (side: number) => Math.max(12, Math.round(((SAMPLES - 1) * side) / Math.max(length, width)));
  const places = (side: number) => Array.from({ length: steps(side) + 1 }, (_, i) => (i * side) / steps(side));
  return { x: places(length), y: places(width) };
}

/** Which interval of `lines` a place is in, and how far along. */
function locate(lines: Float64Array, place: number): [number, number] {
  const at = lines[0] + place;
  let i = 0;
  while (i < lines.length - 2 && lines[i + 1] < at) i++;
  return [i, Math.min(1, Math.max(0, (at - lines[i]) / (lines[i + 1] - lines[i])))];
}

/** Rows along y, as the plate views want them. */
function sample(data: Pick<SandwichData, "x" | "y">, grid: PlateGrid, value: (i: number, j: number, s: number, t: number) => number): number[][] {
  const columns = grid.x.map((place) => locate(data.x, place));
  return grid.y.map((place) => {
    const [j, t] = locate(data.y, place);
    return columns.map(([i, s]) => value(i, j, s, t));
  });
}

/** The displacement w of one surface. */
export function deflectionOn(data: Pick<SandwichData, "x" | "y">, displacement: Float64Array, grid: PlateGrid): number[][] {
  const nj = data.y.length;
  const w = (i: number, j: number) => displacement[(i * nj + j) * 3 + 2];
  return sample(data, grid, (i, j, s, t) => (1 - s) * ((1 - t) * w(i, j) + t * w(i, j + 1)) + s * ((1 - t) * w(i + 1, j) + t * w(i + 1, j + 1)));
}

/** Higher than this makes no difference to anybody, and nothing is infinite. */
const PLENTY = 1e6;

/** Reserve factors: one value per field between the lines, null where nothing was checked. */
export function reservesOn(data: Pick<SandwichData, "x" | "y">, field: Float64Array, grid: PlateGrid): (number | null)[][] {
  const nj = data.y.length - 1;
  return sample(data, grid, (i, j) => field[i * nj + j]).map((row) => row.map((v) => (Number.isNaN(v) ? null : Math.min(v, PLENTY))));
}
