import { describe, expect, it } from "vitest";
import { createStore } from "jotai";
import { jsonTables, quantityTables, rawFile, tablesCsv } from "./rawTables";
import { elamx, lastCall } from "./wasm";
import { batchClient } from "./batchClient";
import { buildCltRequest, laminateDtoOf } from "../store/derivedAtoms";
import { exampleLaminateConfig } from "../store/laminateAtoms";
import { defaultBucklingInput } from "../store/bucklingAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { defaultOptimizationInput, optimizationInputAtom, optimizationStateAtom, runOptimizationAtom } from "../store/optimizationAtoms";
import { defaultMaterial } from "./constants";
import { translate, type MessageKey, type MessageParams } from "../i18n";
import type { Quantity } from "./generated/Quantity";
import type { RawData } from "./generated/RawData";
import type { TableModel } from "./export/table";
import { emptyLoads } from "./types";

/** The default search, with a load to carry. */
const underTension = (materialId: string) => ({
  ...defaultOptimizationInput(materialId),
  constraints: [{ kind: "clt" as const, loads: { ...emptyLoads(), n_x: 1000 } }],
});

const t = (key: MessageKey, params?: MessageParams) => translate("de", key, params);
const material = defaultMaterial();
const config = exampleLaminateConfig("lam", material.id);
const context = { t, locale: "de" as const, names: { [material.id]: "CFK" } };
const clt = buildCltRequest(laminateDtoOf(config), { [material.id]: material }, config.loadCases[0]);

const raw = async (method: Parameters<typeof elamx.compute_raw>[0], request: unknown, options = {}) =>
  JSON.parse(await elamx.compute_raw(method, JSON.stringify(request), options)) as RawData;

function expectWhole(tables: TableModel[]) {
  for (const table of tables) {
    expect(table.rows.length, table.title).toBeGreaterThan(0);
    for (const row of table.rows) expect(row, table.title).toHaveLength(table.columns.length);
  }
}

const quantity = (id: string, axes: [string, string[]][], values: Quantity["values"], unit = ""): Quantity => ({
  id,
  symbol: id,
  name: { de: `Name ${id}`, en: id },
  unit,
  axes: axes.map(([name, labels]) => ({ name: { de: name, en: name }, labels })),
  values,
});

describe("quantities as tables", () => {
  it("put single numbers in one list and lists over the same thing side by side", () => {
    const plies: [string, string[]] = ["Lage", ["1", "2"]];
    const tables = quantityTables(
      [quantity("a", [plies], [1, 2], "mm"), quantity("s", [], ["Infinity"]), quantity("b", [plies], [3, "NaN"]), quantity("c", [["Lage", ["1"]]], [5])],
      context,
    );
    expect(tables.map((table) => table.rows)).toEqual([
      [["Name s", "s", "∞", ""]],
      [["1", 1, 3], ["2", 2, "NaN"]],
      [["1", 5]],
    ]);
    expect(tables[1].columns.map((c) => c.label)).toEqual(["Lage", "Name a a [mm]", "Name b b"]);
  });

  it("run through all but the last axis downwards", () => {
    const [table] = quantityTables([quantity("m", [["i", ["1", "2"]], ["j", ["x", "y"]], ["k", ["u", "v", "w"]]], Array.from({ length: 12 }, (_, i) => i))], context);
    expect(table.columns.map((c) => c.label)).toEqual(["i", "j", "u", "v", "w"]);
    expect(table.rows).toEqual([["1", "x", 0, 1, 2], ["1", "y", 3, 4, 5], ["2", "x", 6, 7, 8], ["2", "y", 9, 10, 11]]);
  });

  it("show every number of a real calculation", async () => {
    const data = await raw("compute_buckling", { laminate: clt.laminate, materials: clt.materials, input: { ...defaultBucklingInput(), m: 4, n: 4 } }, { matrices: true, eigenvectors: true });
    const tables = quantityTables(data.quantities, context);
    expectWhole(tables);
    const numbers = tables.flatMap((table) => table.rows.flat()).filter((cell) => typeof cell === "number");
    expect(numbers).toHaveLength(data.quantities.flatMap((q) => q.values).filter((v) => typeof v === "number").length);
  });
});

describe("requests and answers as tables", () => {
  it("name the materials and make a table of every list", async () => {
    const data = await raw("compute_clt", clt);
    const input = jsonTables(data.input, "Anfrage", context);
    expectWhole(input);
    const layers = input.find((table) => table.title === "laminate.layers");
    expect(layers?.rows).toHaveLength(clt.laminate.layers.length);
    expect(layers?.rows[0]).toContain("CFK");
    expect(input.find((table) => table.title === "materials")?.columns.map((c) => c.label)).toContain("CFK");
    expectWhole(jsonTables(data.result, "Antwort", context));
  });
});

describe("the files", () => {
  it("hold every table and every digit, and the core's answer unchanged", async () => {
    const data = await raw("compute_clt", clt);
    const tables = quantityTables(data.quantities, context);
    const csv = tablesCsv(tables, { locale: "en", sep: ",", decimal: ".", precision: "full" });
    for (const table of tables) expect(csv).toContain(table.title);
    const abd = data.quantities.find((q) => q.id === "clt.abd");
    expect(csv).toContain(String(abd?.values[0]));

    const text = rawFile(data, { calculation: "Beispiel", version: "1", build: "abc" });
    expect(JSON.parse(text)).toMatchObject({
      calculation: "Beispiel",
      build: "abc",
      // Through JSON as well, which has no -0.
      ...(JSON.parse(JSON.stringify(data)) as RawData),
    });
    expect(text).toMatch(/"values": \[[^\n]+\]/);
  });
});

describe("what the raw data are asked about", () => {
  it("is forgotten when the calculation fails", async () => {
    await elamx.compute_clt(JSON.stringify(clt), "raw-tables");
    expect(lastCall("compute_clt", "raw-tables")).not.toBeNull();
    await expect(elamx.compute_clt("{}", "raw-tables")).rejects.toBeDefined();
    expect(lastCall("compute_clt", "raw-tables")).toBeNull();
  });

  it("includes the last search, run again off the interactive worker", async () => {
    const store = createStore();
    store.set(materialsAtom, [material]);
    store.set(optimizationInputAtom, underTension(material.id));
    await store.set(runOptimizationAtom);
    const request = String(lastCall("optimize", "")?.args[0]);
    const again = await batchClient.run({ kind: "call", fn: "compute_raw", args: ["optimize", request, "{}"] }).promise;
    const data = JSON.parse(again ?? "") as RawData;
    expect(data.result).toMatchObject({ angles: store.get(optimizationStateAtom).result?.angles });
    expectWhole(quantityTables(data.quantities, context));
  });
});
