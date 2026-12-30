import { describe, expect, it } from "vitest";
import { notationPieces, roomUnderHeading, rowsOnThisPage } from "./setting";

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

describe("the notes under a table", () => {
  const rows = (n: number) => Array.from({ length: n }, () => 6);
  it.each([
    // rows, room here, room on an empty page, height of the notes, rows here
    ["fit below it", 10, 80, 230, 12, 10],
    ["take its last rows along", 10, 62, 230, 12, 7],
    ["take a short table along", 5, 32, 230, 12, 0],
    ["leave a table alone that fills a page", 38, 230, 230, 12, 35],
    ["do not move one that a page cannot hold with them", 5, 32, 34, 12, 5],
  ])("%s", (_, n, room, page, notes, expected) => {
    expect(rowsOnThisPage(rows(n), room, page, notes)).toBe(expected);
  });
});

it("a heading goes along with a short table that its notes take to the next page", () => {
  const [row, above, notes] = [5.9, 11, 26];
  for (let room = 0; room < 120; room++) {
    if (room < roomUnderHeading(6, notes)) continue;
    expect(rowsOnThisPage(Array(6).fill(row), room - above, 230, notes), `${room} mm`).toBe(6);
  }
  // A longer one is divided, and starts under its heading.
  expect(roomUnderHeading(12, notes)).toBe(roomUnderHeading(12));
});
