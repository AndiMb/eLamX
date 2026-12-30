import { describe, expect, it } from "vitest";
import type { DrapingFigures } from "../generated/DrapingFigures";
import { deviationLimit, drapingScale, scaleLimit } from "./scale";

const figures = (maximum_deviation: number) => ({ maximum_deviation }) as DrapingFigures;

describe("the colour scale of a draping", () => {
  it("ends deviations at the next of eLamX's limits, shared by both variants", () => {
    expect([0, 2, 2.1, 19, 46].map(deviationLimit)).toEqual([2, 2, 5, 20, 45]);
    expect(scaleLimit("warp", 40, [figures(4), figures(12)])).toBe(20);
    expect(scaleLimit("shear", 40, [figures(12)])).toBe(40);
  });

  it("shows the locking angle, and an end above it", () => {
    const scale = drapingScale("shear", 40, 51.9);
    expect(scale.marks.map((m) => m.angle)).toEqual([0, 20, 40, 60]);
    expect(scale.marks[2]).toMatchObject({ kind: "locking", at: 40 / 60 });
    expect(drapingScale("shear", 80, 10).marks.map((m) => m.angle)).toEqual([0, 40, 80]);
    expect(drapingScale("weft", 5, 0).marks.map((m) => m.angle)).toEqual([-5, -2.5, 0, 2.5, 5]);
  });
});
