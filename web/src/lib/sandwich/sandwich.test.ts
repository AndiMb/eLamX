import { createStore } from "jotai";
import { describe, expect, it } from "vitest";
import type { SandwichCheck } from "../generated/SandwichCheck";
import type { SandwichPanel } from "../generated/SandwichPanel";
import type { SandwichSummary } from "../generated/SandwichSummary";
import { defaultSandwichInput } from "../../store/analyses/sandwich";
import { addLaminateAtom, laminateIdsAtom, removeLaminateAtom } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { calculateSandwichAtom, sandwichFailureAtom, sandwichResultsAtom, taskOf } from "../../store/sandwichAtoms";
import { atom } from "jotai";
import { deflectionOn, evenGrid, reservesOn } from "./field";
import { missingChecks, missingStability, sandwichVerdict } from "./verdict";

const ALL: SandwichCheck[] = ["face_top", "face_bottom", "core_shear", "core_normal", "wrinkling_formula_top", "wrinkling_formula_bottom"];

function summary(change: Partial<SandwichSummary> = {}, values: Partial<Record<SandwichCheck, number | null>> = {}): SandwichSummary {
  const reserves = [...new Set([...ALL, ...(Object.keys(values) as SandwichCheck[])])].map((check) => ({
    check,
    value: check in values ? values[check]! : 5,
    x: 0,
    y: 0,
    detail: { kind: "none" } as const,
  }));
  const loaded = reserves.filter((r) => r.value !== null).sort((a, b) => a.value! - b.value!);
  return {
    reserves,
    critical: loaded[0]?.check ?? null,
    warnings: [],
    deflection: 0,
    area_weight: 0,
    eigenvalues: [],
    buckling_bound: false,
    thickness: [1, 20, 1],
    unknowns: 1,
    residual: 0,
    ...change,
  };
}
const plate = { ...defaultSandwichInput(), nx: -10 };

describe("the verdict on a sandwich", () => {
  it("is positive only when nothing is missing", () => {
    expect(sandwichVerdict(plate, summary({}, { buckling: 3 }))).toMatchObject({ state: "holds", missing: [], critical: { check: "buckling" } });
    expect(sandwichVerdict(defaultSandwichInput(), summary()).state).toBe("holds");
  });

  it("names a buckling or wrinkling check that is missing, however large the others are", () => {
    // Not even a line for it
    expect(sandwichVerdict(plate, summary())).toMatchObject({ state: "unknown", missing: [{ check: "buckling", why: "no_result" }] });
    const lost = summary({ warnings: [{ kind: "no_result", check: "wrinkling_top" }] }, { buckling: 3 });
    expect(sandwichVerdict(plate, lost)).toMatchObject({ state: "unknown", missing: [{ check: "wrinkling_top" }] });
    const coarse = summary({ warnings: [{ kind: "coarse_mesh" }] }, { buckling: 3 });
    expect(sandwichVerdict(plate, coarse)).toMatchObject({ state: "unknown", missing: [{ check: "buckling", why: "mesh" }] });
  });

  it("counts a core strength of 0 as not checked", () => {
    expect(missingChecks({ ...plate, core_tension: 0 }, summary({}, { buckling: 3 }))).toEqual([{ check: "core_normal", why: "strength" }]);
  });

  it("puts buckling and wrinkling before the other missing checks", () => {
    const missing = missingChecks({ ...plate, core_tension: 0 }, summary({ warnings: [{ kind: "no_result", check: "wrinkling_bottom" }] }));
    expect(missing.map((m) => m.check)).toEqual(["wrinkling_bottom", "buckling", "core_normal"]);
    expect(missingStability(missing)).toBe("both");
    expect(missingStability(missing.slice(2))).toBeNull();
  });

  it("says that a check fails even when others are missing", () => {
    expect(sandwichVerdict({ ...plate, core_shear_l: 0 }, summary({}, { buckling: 0.9 }))).toMatchObject({ state: "fails", missing: [{ check: "core_shear" }] });
  });

  it("takes a high bound for what it is", () => {
    const tension = summary({ warnings: [{ kind: "coarse_mesh" }], buckling_bound: true }, { buckling: 2e5 });
    expect(sandwichVerdict(plate, tension).state).toBe("holds");
    const low = summary({ warnings: [{ kind: "coarse_mesh" }], buckling_bound: true }, { buckling: 20 });
    expect(sandwichVerdict(plate, low).state).toBe("unknown");
  });

  it("has nothing to say about an unloaded plate", () => {
    const none = Object.fromEntries(ALL.map((check) => [check, null]));
    expect(sandwichVerdict(defaultSandwichInput(), summary({}, none)).state).toBe("unloaded");
  });
});

describe("the request for a sandwich", () => {
  const panel = (change: Partial<SandwichPanel>): SandwichPanel => ({
    upper_laminate: null,
    lower_laminate: null,
    mirrored: true,
    values: { ...defaultSandwichInput("coarse"), nx: -10 },
    ...change,
  });
  const ask = (store: ReturnType<typeof createStore>, p: SandwichPanel) => store.get(atom((get) => taskOf(get, p)));

  it("does not go out without its laminates, nor with one that was deleted", () => {
    const store = createStore();
    const [first] = store.get(laminateIdsAtom);
    store.set(addLaminateAtom, "");
    const second = store.get(laminateIdsAtom)[1];
    expect(ask(store, panel({}))).toEqual({ problem: "noLaminate" });
    expect(ask(store, panel({ upper_laminate: first, mirrored: false }))).toEqual({ problem: "noLower" });
    const both = panel({ upper_laminate: first, lower_laminate: second, mirrored: false });
    expect(ask(store, both)).toHaveProperty("request.lower.id", second);
    store.set(removeLaminateAtom, second);
    expect(ask(store, both)).toEqual({ problem: "gone" });
    // Mirrored it does not need the one that is gone
    expect(ask(store, { ...both, mirrored: true })).toHaveProperty("request.lower", null);
  });

  it("stays the same when a material is renamed", () => {
    const store = createStore();
    const p = panel({ upper_laminate: store.get(laminateIdsAtom)[0] });
    const before = ask(store, p);
    store.set(materialsAtom, (all) => all.map((m) => ({ ...m, name: "renamed" })));
    expect(ask(store, p)).toEqual(before);
  });

  it("is calculated once and kept; a refused one leaves its reason", async () => {
    const store = createStore();
    const p = panel({ upper_laminate: store.get(laminateIdsAtom)[0] });
    const task = ask(store, p);
    if (!("request" in task)) throw new Error("no request");
    await store.set(calculateSandwichAtom, task);
    const [result] = store.get(sandwichResultsAtom);
    expect(result.key).toBe(task.key);
    expect(result.data.summary.reserves.map((r) => r.check)).toContain("buckling");

    const wrong = ask(store, { ...p, values: { ...p.values, length: 0 } });
    if (!("request" in wrong)) throw new Error("no request");
    await store.set(calculateSandwichAtom, wrong);
    expect(store.get(sandwichFailureAtom)).toMatchObject({ key: wrong.key, error: { reason: { code: "value", field: "length" } } });
    expect(store.get(sandwichResultsAtom)).toHaveLength(1);
  });
});

describe("the picture of a sandwich", () => {
  // Two fields along x, one along y, not equally wide
  const data = { x: new Float64Array([-3, -1, 3]), y: new Float64Array([-1, 1]) };

  it("follows the grid lines", () => {
    const grid = evenGrid(data);
    const w = new Float64Array(18);
    data.x.forEach((x, i) => data.y.forEach((y, j) => (w[(i * 2 + j) * 3 + 2] = x + 10 * y)));
    const rows = deflectionOn(data, w, grid);
    expect(rows).toHaveLength(grid.y.length);
    grid.x.forEach((x, i) => expect(rows[0][i]).toBeCloseTo(x - 3 - 10, 9));
  });

  it("leaves a hole where nothing was checked", () => {
    const grid = evenGrid(data);
    const [row] = reservesOn(data, new Float64Array([NaN, Infinity]), grid);
    expect(row[0]).toBeNull();
    expect(row[row.length - 1]).toBe(1e6);
  });
});
