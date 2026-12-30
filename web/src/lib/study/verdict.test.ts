// What a study may say about a point whose material lacks a strength.
import { describe, expect, it } from "vitest";
import { defaultMaterial, type LayerRow } from "../constants";
import { defaultLaminateConfig, defaultLoadCase, type LaminateConfig } from "../../store/laminateAtoms";
import { isFailing } from "../failureMetric";
import { loadCoreInThread } from "../wasm";
import type { CriterionId, MaterialDto } from "../types";
import { evaluatePoint } from "./evaluate";
import { defaultMatrix, type MatrixDef } from "./model";
import { planMatrix, type MatrixLayout, type StudyProject } from "./plan";
import { matrixValue } from "./tables";

const MESSAGES = { lpfNeedsLoads: "", fractionsExceedOne: "", fractionsUndetermined: "", noLayers: "" };

function project(material: Partial<MaterialDto>, n_x: number): StudyProject {
  const layer = (angle: number, i: number): LayerRow => ({
    id: `l${i}`,
    name: "",
    angle,
    thickness: 0.25,
    materialId: "m",
    criterionId: "max_stress",
  });
  const config: LaminateConfig = {
    ...defaultLaminateConfig("a", "A", "m"),
    symmetric: true,
    layers: [0, 90].map(layer),
    loadCases: [{ ...defaultLoadCase("Zug"), id: "zug", dofValues: [n_x, 0, 0, 0, 0, 0] }],
  };
  return {
    laminates: [config],
    materials: [{ ...defaultMaterial(), id: "m", ...material }],
    bucklings: {},
    vibrations: {},
    deformations: {},
    lastPlyFailures: {},
  };
}

async function cell(p: StudyProject, def: Partial<MatrixDef> = {}) {
  const core = await loadCoreInThread();
  const plan = planMatrix({ ...defaultMatrix(), ...def }, p, MESSAGES);
  const result = evaluatePoint(core, plan.points[0]);
  return { result, value: matrixValue(plan.layout as MatrixLayout, [result], 0, 0, "rf") };
}

const STRENGTHS = ["r_par_ten", "r_par_com", "r_nor_ten", "r_nor_com", "r_shear"] as const;
const CRITERIA: CriterionId[] = ["max_stress", "puck", "tsai_wu", "hashin"];

describe("a matrix cell and the strengths it needs", () => {
  // The load is so small that every strength that is there holds.
  it.each(STRENGTHS.flatMap((key) => CRITERIA.map((criterion) => ({ key, criterion }))))(
    "never holds without $key under $criterion",
    async ({ key, criterion }) => {
      const { value } = await cell(project({ [key]: 0 }, 0.01), { columns: "criterion", criteria: [criterion] });
      expect(value !== null && !isFailing(value, "rf"), `RF ${value}`).toBe(false);
    },
  );

  it("has no number then, and names the material", async () => {
    const { result, value } = await cell(project({ r_nor_com: 0 }, 0.01));
    expect(value).toBeNull();
    expect(result).toEqual({ ok: true, values: { min_rf: null }, missingStrengths: ["m"] });
  });

  it("still fails where a strength that is there is exceeded, with the reserve of that ply", async () => {
    const { value } = await cell(project({ r_nor_com: 0, r_nor_ten: 1 }, 5000), { columns: "criterion", criteria: ["fibre_failure"] });
    expect(value).toBeGreaterThan(0);
    expect(value).toBeLessThan(1);
  });

  it.each(STRENGTHS)("never holds in last ply failure without %s", async (key) => {
    const { value } = await cell(project({ [key]: 0 }, 0.01), { output: "lpf" });
    expect(value !== null && !isFailing(value, "rf"), `RF ${value}`).toBe(false);
  });
});
