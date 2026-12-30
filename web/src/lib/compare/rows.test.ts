import { createStore } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { defaultMaterial } from "../constants";
import { compareColumnsAtom, toggleColumnAtom } from "../../store/comparisonColumns";
import { comparisonLoadChoiceAtom, comparisonVariantsAtom, MAX_VARIANTS } from "../../store/comparisonAtoms";
import { defaultLaminateConfig, defaultLoadCase, laminateConfigFamily, laminateIdsAtom } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { compareRows, differenceTo, splitRows } from "./rows";

let store = createStore();

/** Two laminates under one load, the second with its own material. */
async function columns(second: Partial<ReturnType<typeof defaultMaterial>> = {}, n_x = 100) {
  // Mounted first: without a window the catalogue starts over when it is.
  store.sub(laminateIdsAtom, () => {});
  store.sub(compareColumnsAtom, () => {});
  store.set(materialsAtom, [
    { ...defaultMaterial(), id: "a" },
    { ...defaultMaterial(), id: "b", name: "Zweites", ...second },
  ]);
  store.set(laminateIdsAtom, ["a", "b"]);
  for (const id of ["a", "b"]) {
    store.set(laminateConfigFamily(id), {
      ...defaultLaminateConfig(id, id, id),
      loadCases: [{ ...defaultLoadCase("Zug"), id: "z", dofValues: [n_x, 0, 0, 0, 0, 0] }],
    });
  }
  store.set(comparisonVariantsAtom, [
    { laminateId: "a", loadCaseId: "z" },
    { laminateId: "b", loadCaseId: "z" },
  ]);
  await vi.waitFor(() => expect(store.get(compareColumnsAtom).map((c) => c.error ?? (c.result ? "" : "pending"))).toEqual(["", ""]));
  return store.get(compareColumnsAtom);
}

const keys = (rows: { key: string }[]) => rows.map((r) => r.key);

describe("what the comparison shows", () => {
  beforeEach(() => {
    localStorage.clear();
    store = createStore();
  });

  it("puts nothing under differences for two equal columns", async () => {
    const c = await columns();
    const { different, same } = splitRows(compareRows(c), c);
    expect(different).toEqual([]);
    expect(same.length).toBe(compareRows(c).length);
  });

  it("puts what differs first, results before their causes", async () => {
    const c = await columns({ r_nor_ten: 25, rho: 2e-9 });
    const { different, same } = splitRows(compareRows(c), c);
    expect(keys(different)).toEqual(["minRf", "areaWeight"]);
    expect(keys(same)).toContain("ex_simple");
    const [rf, weight] = different.map((row) => differenceTo(row, c[1], c[0]));
    expect(rf.verdict).toBe("worse");
    expect(rf.percent).toBeCloseTo(-50, 1);
    expect(weight).toMatchObject({ differs: true, verdict: "worse" });
    expect(weight.percent).toBeCloseTo(25, 6);
  });

  it("does not call a laminate lighter for want of a density", async () => {
    const c = await columns({ rho: 0 });
    const weight = compareRows(c).find((r) => r.key === "areaWeight")!;
    expect(weight.value!(c[1])).toBeNull();
    expect(differenceTo(weight, c[1], c[0])).toMatchObject({ differs: true, verdict: "neutral", percent: null });
  });

  it("gives no number and no direction where strengths are missing", async () => {
    const c = await columns({ r_nor_com: 0 }, 0.01);
    const rows = compareRows(c);
    const of = (key: string) => rows.find((r) => r.key === key)!;
    expect(c[1].verdict?.state).toBe("missingStrengths");
    expect(c[1].missing).toEqual(["Zweites"]);
    expect(of("minRf").value!(c[1])).toBeNull();
    expect(of("failedPlies").value!(c[1])).toBeNull();
    for (const key of ["verdict", "minRf", "failedPlies"]) {
      expect(differenceTo(of(key), c[1], c[0]), key).toEqual({ differs: true, verdict: "neutral", percent: null });
    }
  });

  it("shows every row for a single column", async () => {
    const [first] = await columns();
    const rows = compareRows([first]);
    expect(splitRows(rows, [first])).toEqual({ different: rows, same: [] });
  });

  it("ticks a variant on and off, up to the limit", () => {
    store.set(laminateIdsAtom, ["a"]);
    store.set(laminateConfigFamily("a"), {
      ...defaultLaminateConfig("a", "a", "a"),
      loadCases: Array.from({ length: MAX_VARIANTS + 1 }, (_, i) => ({ ...defaultLoadCase(`${i}`), id: `${i}` })),
    });
    store.set(comparisonLoadChoiceAtom, "own");
    for (let i = 0; i <= MAX_VARIANTS; i++) store.set(toggleColumnAtom, { laminateId: "a", loadCaseId: `${i}` });
    expect(store.get(comparisonVariantsAtom)).toHaveLength(MAX_VARIANTS);
    store.set(toggleColumnAtom, { laminateId: "a", loadCaseId: "0" });
    expect(store.get(comparisonVariantsAtom).map((v) => v.loadCaseId)).toEqual(["1", "2", "3"]);
  });
});
