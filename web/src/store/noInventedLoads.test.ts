import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createStore } from "jotai";
import { beforeEach, describe, expect, it } from "vitest";
import { defaultMaterial } from "../lib/constants";
import { setupProblem } from "../lib/optimization/setup";
import { exportProject, importProject } from "../lib/projectFile";
import { addAnalysisAtom } from "./analysisAtoms";
import { addVariantAtom, comparisonLoadChoiceAtom } from "./comparisonAtoms";
import { compareColumnsAtom, comparesLoadCasesAtom } from "./comparisonColumns";
import { deformationInputFamily } from "./deformationAtoms";
import {
  activeLoadCaseFamily,
  addLaminateAtom,
  addLoadCaseAtom,
  laminateConfigFamily,
  laminateIdsAtom,
  loadCasesOf,
  updateActiveLoadCaseAtom,
} from "./laminateAtoms";
import { lastPlyFailureInputFamily, lastPlyFailureStorageKey } from "./lastPlyFailureAtoms";
import { materialsAtom } from "./materialsAtoms";
import { optimizationInputAtom, optimizerAtom, resolvedOptimizationInputAtom } from "./optimizationAtoms";
import { pressureVesselInputFamily } from "./pressureVesselAtoms";
import { loadProjectAtom, projectSnapshotAtom } from "./projectAtoms";
import { placeAtom } from "./workspaceAtoms";

// A number the user did not enter must not decide what the result says.

const ALL = readFileSync(
  fileURLToPath(new URL("../../../elamx-core/core/tests/golden/java/all_fields_java.elamx", import.meta.url)),
  "utf8",
);

let store: ReturnType<typeof createStore>;
beforeEach(() => {
  localStorage.clear();
  store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK" }]);
  store.set(laminateIdsAtom, []);
});

function laminate(load: number): string {
  const id = store.set(addLaminateAtom, "m");
  store.set(updateActiveLoadCaseAtom, { laminateId: id, update: (c) => ({ ...c, dofValues: [load, 0, 0, 0, 0, 0] }) });
  return id;
}

describe("a file without a calculation", () => {
  it("gets none by being opened, and none by being saved", async () => {
    const source = ALL.replace(/<calculation[\s>][\s\S]*?<\/calculation>/g, "");
    expect(source).not.toContain("<calculation");
    store.set(loadProjectAtom, await importProject(source));
    for (const id of store.get(laminateIdsAtom)) {
      expect(store.get(activeLoadCaseFamily(id)).dofValues).toEqual([0, 0, 0, 0, 0, 0]);
    }
    expect(await exportProject(store.get(projectSnapshotAtom))).not.toContain("<calculation");
  });
  it("gets one with the first load that is entered", async () => {
    store.set(loadProjectAtom, await importProject(ALL.replace(/<calculation[\s>][\s\S]*?<\/calculation>/g, "")));
    const id = store.get(laminateIdsAtom)[0];
    store.set(updateActiveLoadCaseAtom, { laminateId: id, update: (c) => ({ ...c, deltaT: 5 }) });
    expect(store.get(laminateConfigFamily(id)).loadCases).toHaveLength(1);
    expect(store.get(activeLoadCaseFamily(id)).deltaT).toBe(5);
  });
});

describe("what a new calculation starts with", () => {
  it("is no load on a new laminate", () => {
    const id = store.set(addLaminateAtom, "m");
    expect(loadCasesOf(store.get(laminateConfigFamily(id)))[0].dofValues).toEqual([0, 0, 0, 0, 0, 0]);
    expect(store.get(deformationInputFamily(id)).loads.every((l) => l.force === 0)).toBe(true);
    expect(store.get(pressureVesselInputFamily(id)).pressure).toBe(0);
  });

  it("is the laminate's own load case for last ply failure", () => {
    const id = laminate(200);
    // Shown before there is an analysis, and taken into one that is added.
    expect(store.get(lastPlyFailureInputFamily(id)).loads.n_x).toBe(200);
    store.set(lastPlyFailureInputFamily(id), (c) => ({ ...c, j_a: 1.5 }));
    expect(store.get(lastPlyFailureInputFamily(id))).toMatchObject({ j_a: 1.5, loads: { n_x: 200 } });
    expect(localStorage.getItem(lastPlyFailureStorageKey(id))).toContain('"n_x":200');

    const other = laminate(300);
    store.set(addAnalysisAtom, { kind: "lastPlyFailure", ownerId: other, label: "LPF" });
    expect(store.get(lastPlyFailureInputFamily(other)).loads.n_x).toBe(300);
  });

  it("is the load case last looked at for the optimisation, or none", () => {
    laminate(200);
    const id = laminate(300);
    store.set(placeAtom, { laminateId: id, moduleId: "clt" });
    expect(store.get(resolvedOptimizationInputAtom).constraints).toMatchObject([{ kind: "clt", loads: { n_x: 300 } }]);
    store.set(optimizationInputAtom, (c) => ({ ...c, thickness: 0.2 }));
    expect(store.get(optimizationInputAtom)).toMatchObject({ thickness: 0.2, constraints: [{ loads: { n_x: 300 } }] });

    const empty = createStore();
    localStorage.clear();
    const setup = empty.get(resolvedOptimizationInputAtom);
    expect(setup.constraints).toMatchObject([{ loads: { n_x: 0 } }]);
    // No load to carry is no question: any stack would do.
    expect(setupProblem(setup, empty.get(optimizerAtom), [])?.key).toBe("comparison.opt.loadMissing");
  });
});

describe("the comparison", () => {
  it("offers laminates before and after the first is chosen, and load cases where each keeps its own", () => {
    const id = store.set(addLaminateAtom);
    expect(store.get(comparesLoadCasesAtom)).toBe(false);
    store.set(addVariantAtom, { laminateId: id, loadCaseId: store.get(activeLoadCaseFamily(id)).id });
    expect(store.get(comparesLoadCasesAtom)).toBe(false);
    store.set(comparisonLoadChoiceAtom, "own");
    expect(store.get(comparesLoadCasesAtom)).toBe(true);
  });

  it("puts one load on every laminate", () => {
    const [a, b] = [laminate(200), laminate(1000)];
    for (const id of [a, b]) store.set(addVariantAtom, { laminateId: id, loadCaseId: store.get(activeLoadCaseFamily(id)).id });
    expect(store.get(compareColumnsAtom).map((c) => c.dofValues[0])).toEqual([200, 200]);
    store.set(comparisonLoadChoiceAtom, store.get(activeLoadCaseFamily(b)).id);
    expect(store.get(compareColumnsAtom).map((c) => c.dofValues[0])).toEqual([1000, 1000]);
    store.set(comparisonLoadChoiceAtom, "own");
    expect(store.get(compareColumnsAtom).map((c) => c.dofValues[0])).toEqual([200, 1000]);
  });
  it("still compares two load cases of one laminate", () => {
    const id = laminate(200);
    const first = store.get(activeLoadCaseFamily(id)).id;
    const second = store.set(addLoadCaseAtom, id);
    store.set(updateActiveLoadCaseAtom, { laminateId: id, update: (c) => ({ ...c, dofValues: [500, 0, 0, 0, 0, 0] }) });
    for (const loadCaseId of [first, second]) store.set(addVariantAtom, { laminateId: id, loadCaseId });
    expect(store.get(compareColumnsAtom).map((c) => c.dofValues[0])).toEqual([200, 500]);
  });
});
