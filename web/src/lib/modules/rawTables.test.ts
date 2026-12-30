import { describe, expect, it } from "vitest";
import type { Quantity } from "../generated/Quantity";
import { quantityTable } from "./rawTables";

const axis = (name: string, n: number) => ({ name: { de: name, en: name }, labels: Array.from({ length: n }, (_, i) => `${name}${i}`) });
const quantity = (...axes: ReturnType<typeof axis>[]): Quantity => {
  const count = axes.reduce((n, a) => n * a.labels.length, 1);
  return { id: "q", symbol: "Q", name: { de: "Größe", en: "Quantity" }, unit: "mm", axes, values: Array.from({ length: count }, (_, i) => i) };
};

describe("raw quantities as tables", () => {
  it("puts the last axis across and the others down", () => {
    const table = quantityTable(quantity(axis("a", 2), axis("b", 2), axis("c", 3)), "value", "en");
    expect(table.title).toBe("Quantity, Q [mm]");
    expect(table.columns.map((c) => c.label)).toEqual(["a", "b", "c0", "c1", "c2"]);
    expect(table.rows).toEqual([
      ["a0", "b0", 0, 1, 2],
      ["a0", "b1", 3, 4, 5],
      ["a1", "b0", 6, 7, 8],
      ["a1", "b1", 9, 10, 11],
    ]);
  });

  it("puts a long last axis down as well, and loses no value", () => {
    const table = quantityTable(quantity(axis("a", 2), axis("b", 30)), "value", "de");
    expect(table.columns).toHaveLength(3);
    expect(table.rows).toHaveLength(60);
    expect(table.rows[31]).toEqual(["a1", "b1", 31]);
  });
});
