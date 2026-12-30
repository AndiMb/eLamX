// Reading reserve factors out of the core's JSON.
//
// JSON knows neither infinity nor "not a number", and the core writes `null`
// for both - which in a comparison counts as 0, and in `Math.min` as well.
// The two mean opposite things: a ply no load reaches has an infinite reserve,
// a criterion that divided zero by zero has said nothing. They can be told
// apart by the failure mode, which only an undamaged ply leaves empty.

interface RawReserve {
  minimal_reserve_factor: number | null;
  failure_name: string;
}

function isReserve(value: unknown): value is RawReserve {
  return typeof value === "object" && value !== null && "minimal_reserve_factor" in value;
}

/** `JSON.parse` for a response with reserve factors in it, `Infinity` and
 *  `NaN` put back where the core had them. */
export function parseReserves<T>(json: string): T {
  return JSON.parse(json, (_key, value: unknown) => {
    if (isReserve(value) && value.minimal_reserve_factor === null) {
      value.minimal_reserve_factor = value.failure_name === "" ? Infinity : NaN;
    }
    return value;
  }) as T;
}
