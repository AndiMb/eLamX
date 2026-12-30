import { describe, expect, it } from "vitest";
import { patternView, yarnLine } from "./pattern";

describe("the picture of a flat pattern", () => {
  // A strip along the warp
  const strip = new Float32Array([-50, -5, 50, -5, 50, 5, -50, 5]);

  it("turns the warp to its angle and fits", () => {
    const view = patternView(strip, 90, 200, 138);
    const [[x, y], [, below]] = [view.toScreen(50, 0), view.toScreen(-50, 0)];
    expect(x).toBeCloseTo(100, 6);
    expect(y).toBeCloseTo(14, 6);
    expect(below).toBeCloseTo(114, 6);
  });

  it("joins the pieces of the first yarns, and leaves the others", () => {
    const pieces = new Float32Array([0, 0, 5, 0, -5, 0, 0, 0, 0, 0, 1, 5, 0, 5, 5, 5]);
    const start = new Uint8Array([1, 1, 1, 0]);
    expect(yarnLine(pieces, start, false)).toEqual([[-5, 0], [5, 0]]);
    expect(yarnLine(pieces, start, true)).toEqual([[0, 0], [1, 5]]);
  });

  it("finds the place under the pointer again", () => {
    const view = patternView(strip, 30, 300, 200);
    const [x, y] = view.toPattern(...view.toScreen(12, -3));
    expect(x).toBeCloseTo(12, 6);
    expect(y).toBeCloseTo(-3, 6);
  });
});
