// Reading reserve factors out of the core's JSON.
//
// JSON knows neither infinity nor "not a number", and the core writes `null`
// for both - which in a comparison counts as 0, and in `Math.min` as well.
// The two mean opposite things: a ply no load reaches has an infinite reserve,
// a criterion that cannot be evaluated has said nothing. Only the latter comes
// with a `note` that says why - see ./reserveFactorNotes.
import type { ReserveFactorNote } from "./generated/ReserveFactorNote";

interface RawReserve {
  minimal_reserve_factor: number | null;
  note?: ReserveFactorNote | null;
}

function isReserve(value: unknown): value is RawReserve {
  return typeof value === "object" && value !== null && "minimal_reserve_factor" in value;
}

/** `JSON.parse` for a response with reserve factors in it, `Infinity` and
 *  `NaN` put back where the core had them. */
export function parseReserves<T>(json: string): T {
  return JSON.parse(json, (_key, value: unknown) => {
    if (isReserve(value) && value.minimal_reserve_factor === null) {
      // The one note that comes with a number: a yield criterion on a ply.
      const undefinedFactor = value.note && value.note.kind !== "not_isotropic";
      value.minimal_reserve_factor = undefinedFactor ? NaN : Infinity;
    }
    return value;
  }) as T;
}
