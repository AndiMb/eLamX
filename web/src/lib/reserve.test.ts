import { describe, expect, it } from "vitest";
import { parseReserves } from "./reserve";

describe("reserve factors out of the core's JSON", () => {
  it("tells an infinite reserve from one without a number", () => {
    const read = (name: string, value: number | null) =>
      parseReserves<{ rf: { minimal_reserve_factor: number } }>(
        JSON.stringify({ rf: { failure_name: name, minimal_reserve_factor: value } }),
      ).rf.minimal_reserve_factor;
    expect(read("", null)).toBe(Infinity);
    expect(read("MatrixFailure", null)).toBeNaN();
    expect(read("MatrixFailure", 1.5)).toBe(1.5);
  });

  it("leaves every other null alone", () => {
    expect(parseReserves<{ a: null }>('{"a":null}').a).toBeNull();
  });
});
