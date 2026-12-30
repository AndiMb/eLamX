import { expect, it } from "vitest";
import { buildCltRequest, laminateDtoOf } from "../store/derivedAtoms";
import { defaultLaminateConfig, defaultLoadCase } from "../store/laminateAtoms";
import { defaultMaterial } from "./constants";
import { rawComparison, rawStudy } from "./rawProject";

it("gives the raw data of every laminate compared, each under its name", async () => {
  const config = { ...defaultLaminateConfig("l", "L", "m") };
  config.layers = [{ id: "p", name: "", angle: 0, thickness: 1, materialId: "m", criterionId: "puck" }];
  const request = buildCltRequest(laminateDtoOf(config), { m: { ...defaultMaterial(), id: "m" } }, defaultLoadCase("1"));
  const raw = await rawComparison([
    { name: "A", request },
    { name: "A", request },
  ]);
  expect(Object.keys(raw.input as object)).toEqual(["1 A", "2 A"]);
  expect(new Set(raw.quantities.map((q) => q.id)).size).toBe(raw.quantities.length);
  expect(raw.quantities.at(-1)!.name.de).toMatch(/^2 A: /);
});

it("keeps a study's gap as a gap", async () => {
  const raw = await rawStudy(
    "sweep",
    [],
    { hash: "h", status: "done", points: [{ ok: true, values: { ex: 5 } }, { ok: false, error: "x" }] } as never,
    (key) => key,
  );
  expect(raw.quantities).toMatchObject([{ id: "ex", unit: "MPa", values: [5, "NaN"] }]);
});
