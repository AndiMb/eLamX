import { describe, expect, it } from "vitest";
import { bucklingRawData, cltRawData, combinedCsv, flattenJson, genericRawData, plyStateTable, rawJson } from "./rawData";
import { elamx, lastCall } from "./wasm";
import { buildCltRequest, laminateDtoOf } from "../store/derivedAtoms";
import { exampleLaminateConfig } from "../store/laminateAtoms";
import { defaultBucklingInput } from "../store/bucklingAtoms";
import { defaultMaterial } from "./constants";
import { translate, type MessageKey, type MessageParams } from "../i18n";
import type { BucklingResponse, CltResponse } from "./types";
import type { BucklingRequest } from "./generated/BucklingRequest";

const t = (key: MessageKey, params?: MessageParams) => translate("de", key, params);
const context = { t, locale: "de" as const };
const material = defaultMaterial();
const config = exampleLaminateConfig("lam", material.id);
const names = { materials: { [material.id]: "CFK" }, layers: {} };

async function solve(patch = {}) {
  const request = buildCltRequest(laminateDtoOf(config), { [material.id]: { ...material, ...patch } }, config.loadCases[0]);
  const response = JSON.parse(await elamx.compute_clt(JSON.stringify(request), "raw-test")) as CltResponse;
  return { request, response };
}

describe("raw data", () => {
  it("files the exact request with its answer", async () => {
    const { request, response } = await solve();
    const call = lastCall("compute_clt", "raw-test");
    expect(JSON.parse(String(call?.args[0]))).toEqual(request);
    expect(JSON.parse(call?.value ?? "")).toEqual(response);
    expect(lastCall("compute_clt", "someone else")).toBeNull();
  });

  it("the example holds, so a first start shows a laminate that works", async () => {
    const { response } = await solve();
    const rf = Math.min(...response.layer_results.flatMap((r) => [r.rr_lower.minimal_reserve_factor, r.rr_upper.minimal_reserve_factor]));
    expect(rf).toBeGreaterThan(1.1);
    expect(rf).toBeLessThan(3);
  });

  it("lists every ply at both surfaces, with the core's own numbers", async () => {
    const { response } = await solve();
    const table = plyStateTable(response.layer_results, response.layer_contributions, {
      ...context,
      quantity: "stress",
      system: "local",
    });
    expect(table.rows).toHaveLength(16);
    expect(table.rows[0].slice(4, 7)).toEqual(response.layer_results[0].sss_upper.stress);
    expect(table.rows[1].slice(4, 7)).toEqual(response.layer_results[0].sss_lower.stress);
    // The outer surfaces are at plus and minus half the thickness.
    expect(table.rows[0][3]).toBeCloseTo(0.5, 12);
    expect(table.rows[15][3]).toBeCloseTo(-0.5, 12);
  });

  it("covers input, intermediate values, results and formulas of a ply calculation", async () => {
    const { request, response } = await solve();
    const raw = cltRawData(request, response, names, context);
    expect(raw.sections.map((s) => s.id)).toEqual(["input", "intermediate", "result"]);
    expect(raw.formulas.length).toBeGreaterThan(2);
    for (const table of raw.sections.flatMap((s) => s.tables)) {
      expect(table.rows.length).toBeGreaterThan(0);
      for (const row of table.rows) expect(row).toHaveLength(table.columns.length);
    }
  });

  it("has no reserve of zero where the strengths are missing", async () => {
    const { request, response } = await solve({ r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 });
    const raw = cltRawData(request, response, names, context);
    const plies = raw.sections.flatMap((s) => s.tables).filter((table) => table.columns.some((c) => c.key === "rf"));
    expect(plies).toHaveLength(4);
    for (const table of plies) {
      const rf = table.columns.findIndex((c) => c.key === "rf");
      const mode = table.columns.findIndex((c) => c.key === "mode");
      for (const row of table.rows) expect([row[rf], row[mode]]).toEqual(["nicht bestimmbar", null]);
    }
    expect(combinedCsv(raw, { locale: "de", sep: ";", decimal: ",", precision: "full" })).toContain("nicht bestimmbar");
  });

  it("covers a buckling calculation with a stiffener", async () => {
    const { request } = await solve();
    const buckling: BucklingRequest = {
      laminate: request.laminate,
      materials: request.materials as BucklingRequest["materials"],
      input: {
        ...defaultBucklingInput(),
        stiffeners: [{ name: "S1", direction: "x", position: 0, profile: "i_profile", w1: 20, t1: 2, e: 70000, g: 26000, rho: 2.7e-9 }],
      },
    };
    const response = JSON.parse(await elamx.compute_buckling(JSON.stringify(buckling))) as BucklingResponse;
    const raw = bucklingRawData(buckling, response, names, context);
    const titles = raw.sections.flatMap((s) => s.tables.map((table) => table.title));
    expect(titles.some((title) => title.includes("S1"))).toBe(true);
    expect(raw.sections[1].tables[0].rows[0][1]).toBe(response.critical_factor);
  });

  it("puts every table into one CSV, with every digit", async () => {
    const { request, response } = await solve();
    const raw = cltRawData(request, response, names, context);
    const csv = combinedCsv(raw, { locale: "en", sep: ",", decimal: ".", precision: "full" });
    for (const table of raw.sections.flatMap((s) => s.tables)) expect(csv).toContain(table.title);
    expect(csv).toContain(String(response.layer_results[0].sss_upper.stress[0]));
  });

  it("flattens any other answer and says what it left out", () => {
    expect(flattenJson({ a: [1, { b: "x" }], c: null, d: true }).rows).toEqual([
      ["a[0]", 1],
      ["a[1].b", "x"],
      ["c", null],
      ["d", "true"],
    ]);
    const { rows, omitted } = flattenJson(Array.from({ length: 10 }, (_, i) => i), 4);
    expect([rows.length, omitted]).toEqual([4, 6]);
    const table = genericRawData({}, Array.from({ length: 500 }, (_, i) => i), t).sections[1].tables[0];
    expect(String(table.rows.at(-1)?.[0])).toContain("100");
  });

  it("writes a file that says what made it", () => {
    const file = JSON.parse(rawJson({ calculation: "Berechnung", version: "1", build: "abc", request: { a: 1 }, response: 2 }));
    expect(file).toMatchObject({ calculation: "Berechnung", build: "abc", request: { a: 1 }, response: 2 });
    expect(file.units).toContain("MPa");
  });
});
