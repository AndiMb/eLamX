import { describe, expect, it } from "vitest";
import { notationPieces, rowsOnThisPage } from "./setting";

describe("a symbol in a table", () => {
  it.each([
    ["K_t", [{ text: "K" }, { text: "t", sub: true }]],
    ["σ_r,max", [{ text: "σ" }, { text: "r,max", sub: true }]],
    ["σ_N/σ₀", [{ text: "σ" }, { text: "N", sub: true }, { text: "/σ₀" }]],
    ["√(E_θ/E_r)", [{ text: "√(E" }, { text: "θ", sub: true }, { text: "/E" }, { text: "r", sub: true }, { text: ")" }]],
    ["n_crit [N/mm]", [{ text: "n" }, { text: "crit", sub: true }, { text: " [N/mm]" }]],
    ["x̄", [{ text: "x", bar: true }]],
    ["RF", [{ text: "RF" }]],
  ])("%s has its index below the line", (text, pieces) => {
    expect(notationPieces(text)).toEqual(pieces);
  });
});

it("leaves the underscore of a name alone", () => {
  expect(notationPieces("Panel_2 [90/0\u0304]s", false)).toEqual([{ text: "Panel_2 [90/" }, { text: "0", bar: true }, { text: "]s" }]);
});

describe("where a table breaks", () => {
  const rows = (n: number) => Array.from({ length: n }, () => 6);
  it.each([
    // rows, room here, room on an empty page, rows on this page
    ["fits", 10, 60, 230, 10],
    ["would begin with two rows", 14, 14, 230, 0],
    ["has room for four", 14, 26, 230, 4],
    ["would leave one row over", 12, 67, 230, 9],
    ["is too short to be divided", 6, 32, 230, 0],
    ["is longer than a page", 60, 100, 230, 16],
    ["starts on an empty page", 60, 230, 230, 38],
  ])("one that %s", (_, n, room, page, expected) => {
    expect(rowsOnThisPage(rows(n), room, page)).toBe(expected);
  });
});
