// What may be said about a plate's deflection. "Below the limit" only where a
// limit is set, the load is there and nothing speaks against the number.
import type { DeformationInputDto } from "./types";
import { plateChecks } from "./plateChecks";

/** Above this fraction of the shorter edge, a linear plate theory is being
 *  asked a question it cannot answer. */
const LARGE_DEFLECTION_FRACTION = 0.1;

export type DeflectionDoubt = "large" | "symmetry" | "terms";

export type DeflectionVerdict =
  | { state: "unloaded" | "unknown" }
  | { state: "value" | "holds" | "fails" | "uncertain"; magnitude: number; doubts: DeflectionDoubt[] };

export function hasTransverseLoad(input: Pick<DeformationInputDto, "loads">): boolean {
  return input.loads.some((load) => load.force !== 0);
}

export function isLargeDeflection(input: Pick<DeformationInputDto, "length" | "width">, magnitude: number): boolean {
  return magnitude > LARGE_DEFLECTION_FRACTION * Math.min(input.length, input.width);
}

export function deflectionVerdict(
  input: DeformationInputDto,
  result: { maxDeflection: number | null; minDeflection: number | null; symmetryWarning: boolean },
): DeflectionVerdict {
  if (!hasTransverseLoad(input)) return { state: "unloaded" };
  // JSON has no NaN: the core's one arrives as null.
  const extremes = [result.maxDeflection, result.minDeflection];
  if (!extremes.every((v) => typeof v === "number" && Number.isFinite(v))) return { state: "unknown" };
  const magnitude = Math.max(...extremes.map((v) => Math.abs(v as number)));

  const doubts: DeflectionDoubt[] = [];
  if (isLargeDeflection(input, magnitude)) doubts.push("large");
  if (result.symmetryWarning) doubts.push("symmetry");
  if (plateChecks(input).some((c) => c.message === "plate.check.terms")) doubts.push("terms");

  const limit = input.max_displacement_z;
  if (!(limit > 0)) return { state: "value", magnitude, doubts };
  if (magnitude > limit) return { state: "fails", magnitude, doubts };
  return { state: doubts.length > 0 ? "uncertain" : "holds", magnitude, doubts };
}
