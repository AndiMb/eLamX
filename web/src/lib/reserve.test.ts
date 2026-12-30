import { describe, expect, it } from "vitest";
import { parseReserves } from "./reserve";

describe("reserve factors out of the core's JSON", () => {
  it("tells an infinite reserve from one without a number", () => {
    const read = (note: object | undefined, value: number | null) =>
      parseReserves<{ rf: { minimal_reserve_factor: number } }>(
        JSON.stringify({ rf: { note, minimal_reserve_factor: value } }),
      ).rf.minimal_reserve_factor;
    expect(read(undefined, null)).toBe(Infinity);
    expect(read({ kind: "undefined" }, null)).toBeNaN();
    expect(read({ kind: "not_isotropic" }, null)).toBe(Infinity);
    expect(read(undefined, 1.5)).toBe(1.5);
  });

  it("leaves every other null alone", () => {
    expect(parseReserves<{ a: null }>('{"a":null}').a).toBeNull();
  });
});
