import { describe, expect, it } from "vitest";
import { bucklingFormulas, cltFormulas, plyStateTable } from "./rawData";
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
const names = { [material.id]: "CFK" };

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

  it("lists every ply at both surfaces and in the middle, with the core's own numbers", async () => {
    const { response } = await solve();
    const table = plyStateTable(response.layer_results, response.layer_contributions, {
      ...context,
      quantity: "stress",
      system: "local",
    });
    expect(table.rows).toHaveLength(24);
    expect(table.rows[0].slice(4, 7)).toEqual(response.layer_results[0].sss_upper.stress);
    expect(table.rows[1].slice(4, 7)).toEqual(response.layer_results[0].middle!.sss.stress);
    expect(table.rows[2].slice(4, 7)).toEqual(response.layer_results[0].sss_lower.stress);
    // The outer surfaces are at plus and minus half the thickness.
    expect(table.rows[0][3]).toBeCloseTo(0.5, 12);
    expect(table.rows[23][3]).toBeCloseTo(-0.5, 12);
  });

  it("gives the formulas of a laminate and of a buckling calculation", async () => {
    const { request, response } = await solve();
    expect(cltFormulas(request, response, names, context).length).toBeGreaterThan(2);
    const buckling = { laminate: request.laminate, materials: request.materials, input: defaultBucklingInput() } as BucklingRequest;
    const answer = JSON.parse(await elamx.compute_buckling(JSON.stringify(buckling))) as BucklingResponse;
    expect(bucklingFormulas(buckling, answer, context)).toHaveLength(1);
    expect(bucklingFormulas(buckling, { ...answer, critical_factor: null }, context)).toEqual([]);
  });
});
