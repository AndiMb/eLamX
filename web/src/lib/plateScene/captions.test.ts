import { describe, expect, it } from "vitest";
import { placeCaptions } from "./captions";

const place = (x: number, y: number, text = "nx = -1 N/mm") => placeCaptions([{ text, x, y }], 400, 280)[0];

describe("the captions over a plate", () => {
  it("stay where they belong while that spot is free", () => {
    expect(place(200, 140)).toMatchObject({ x: 200, y: 140 });
  });

  it("leave the axis cross and the exaggeration readable", () => {
    const beside = place(360, 240);
    const right = beside.x + ("nx = -1 N/mm".length * 6.6 + 12) / 2;
    expect(right <= 400 - 74 || beside.y + 10 <= 280 - 74).toBe(true);
    expect(place(60, 270).y + 10).toBeLessThanOrEqual(280 - 34);
  });

  it("do not leave the canvas", () => {
    expect(place(-30, 100).x).toBeGreaterThan(40);
    expect(place(500, 100).x).toBeLessThan(360);
  });

  it("do not cover each other", () => {
    const [a, b] = placeCaptions([{ text: "nx = 1 N/mm", x: 200, y: 140 }, { text: "ny = 1 N/mm", x: 205, y: 142 }], 400, 280);
    expect(Math.abs(a.y - b.y) >= 20 || Math.abs(a.x - b.x) >= 80).toBe(true);
  });
});
