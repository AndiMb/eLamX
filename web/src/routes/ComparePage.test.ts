import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { defaultMaterial } from "../lib/constants";
import { collectResults } from "../lib/report/collect";
import { defaultReportTemplate } from "../lib/report/model";
import { parseReserves } from "../lib/reserve";
import { reserveOf, strengthVerdict } from "../lib/strengthVerdict";
import type { CltResponse } from "../lib/types";
import { elamx } from "../lib/wasm";
import { takeSnapshot } from "../lib/compare/snapshot";
import { addSnapshotAtom, comparisonLoadChoiceAtom, comparisonVariantsAtom, MAX_VARIANTS, removeSnapshotAtom, snapshotsAtom, snapshotVariant } from "../store/comparisonAtoms";
import {
  addColumnAtom,
  chosenColumnsAtom,
  compareColumnsAtom,
  comparesLoadCasesAtom,
  comparisonLoadAtom,
  makeRoomAtom,
  removeColumnAtom,
  toggleColumnAtom,
} from "../store/comparisonColumns";
import { defaultLaminateConfig, defaultLoadCase, laminateConfigFamily, laminateIdsAtom, loadCasesOf, removeLaminateAtom, removeLoadCaseAtom } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { projectSnapshotAtom } from "../store/projectAtoms";
import { ComparePage } from "./ComparePage";

vi.hoisted(() => {
  const media = { matches: false, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("window", { localStorage, matchMedia: () => media, addEventListener: () => {}, removeEventListener: () => {} });
});

// The width of the window needs a browser.
vi.mock("../lib/useIsMobile", () => ({ useIsMobile: () => false, useIsNarrow: () => false }));

type Store = ReturnType<typeof createStore>;
const IDS = ["A", "B", "C", "D", "E"];
const strong = { r_par_ten: 2000, r_par_com: 1200, r_nor_ten: 60, r_nor_com: 200, r_shear: 90 };

/** Five laminates, the first ones with three load cases. */
function project(): Store {
  const store = createStore();
  store.sub(laminateIdsAtom, () => {});
  store.sub(compareColumnsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), ...strong, id: "m", name: "CFK" }]);
  store.set(laminateIdsAtom, IDS);
  IDS.forEach((id, i) =>
    store.set(laminateConfigFamily(id), {
      ...defaultLaminateConfig(id, `Laminat ${id}`, "m"),
      layers: [0, 45, 90].map((angle, k) => ({ id: `${id}${k}`, name: "", angle: angle + 7 * i, thickness: 0.2 + 0.05 * i, materialId: "m", criterionId: "max_stress" as const })),
      loadCases: Array.from({ length: i < 3 ? 3 : 1 }, (_, k) => ({ ...defaultLoadCase(`LF ${id}${k}`), id: `${id}-${k}`, dofValues: [50 * (k + 1) + i, 10 * i, 0, 0, 0, 0] })),
    }),
  );
  return store;
}

/** The same project and the same choice in a window that was just opened. */
function reopened(store: Store): Store {
  const fresh = createStore();
  fresh.sub(laminateIdsAtom, () => {});
  fresh.set(materialsAtom, store.get(materialsAtom));
  fresh.set(laminateIdsAtom, store.get(laminateIdsAtom));
  for (const id of store.get(laminateIdsAtom)) fresh.set(laminateConfigFamily(id), store.get(laminateConfigFamily(id)));
  fresh.set(snapshotsAtom, store.get(snapshotsAtom));
  fresh.set(comparisonLoadChoiceAtom, store.get(comparisonLoadChoiceAtom));
  fresh.set(comparisonVariantsAtom, store.get(comparisonVariantsAtom));
  fresh.sub(compareColumnsAtom, () => {});
  return fresh;
}

const settled = (store: Store) => vi.waitFor(() => expect(store.get(compareColumnsAtom).every((c) => c.result || c.error)).toBe(true), { interval: 1 });
const page = (store: Store) => renderToStaticMarkup(createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(ComparePage))));

/** What the page may never do, whatever led to it. */
async function check(store: Store, what: string) {
  await settled(store);
  const columns = store.get(compareColumnsAtom);
  const common = store.get(comparisonLoadAtom);
  expect(new Set(columns.map((c) => c.key)).size, what).toBe(columns.length);
  if (common) {
    const shown = columns.map((c) => c.variant.snapshotId ?? c.variant.laminateId);
    expect(new Set(shown).size, what).toBe(shown.length);
    for (const c of columns) expect(c.dofValues, what).toEqual(common.dofValues);
  }
  const materials = Object.fromEntries(store.get(materialsAtom).map((m) => [m.id, m]));
  for (const c of columns) {
    const direct = parseReserves<CltResponse>(await elamx.compute_clt(JSON.stringify(c.request)));
    expect(reserveOf(c.verdict), `${what}, ${c.key}`).toBe(reserveOf(strengthVerdict(direct, materials)));
  }
  return columns;
}

async function reported(store: Store) {
  const template = { ...defaultReportTemplate(), sections: ["comparison" as const], laminates: [] };
  const { comparison } = await collectResults(template, store.get(projectSnapshotAtom), elamx, () => "", { comparisonLoad: store.get(comparisonLoadAtom) });
  return comparison.map((c) => [c.laminateName, c.loadCaseName, c.clt ? reserveOf(c.verdict) : null]);
}

let store: Store;
beforeEach(() => {
  localStorage.clear();
  store = project();
});

describe("one load for all columns after each had its own", () => {
  const choose = () => {
    store.set(comparisonLoadChoiceAtom, "own");
    for (const loadCaseId of ["A-0", "A-1", "A-2"]) store.set(toggleColumnAtom, { laminateId: "A", loadCaseId });
    store.set(toggleColumnAtom, { laminateId: "B", loadCaseId: "B-0" });
  };

  it("shows each laminate once, on the page and in the report", async () => {
    choose();
    expect(await check(store, "own")).toHaveLength(4);
    for (const id of ["A-2", "B-1", "A-0"]) {
      store.set(comparisonLoadChoiceAtom, id);
      const columns = await check(store, id);
      expect(columns.map((c) => c.laminateName)).toEqual(["Laminat A", "Laminat B"]);
      expect(page(store).match(/compare-title/g)).toHaveLength(2);
      expect(await reported(store)).toEqual(columns.map((c) => [c.laminateName, c.loadCaseName, reserveOf(c.verdict)]));
    }
    store.set(comparisonLoadChoiceAtom, "own");
    expect((await check(store, "own again")).map((c) => c.loadCaseName)).toEqual(["LF A0", "LF A1", "LF A2", "LF B0"]);
  });

  it("removes a laminate with one press, and counts the room in columns", async () => {
    choose();
    store.set(comparisonLoadChoiceAtom, "B-1");
    // Four were chosen, two are shown: there is room for two more.
    for (const id of ["C", "D", "E"]) store.set(toggleColumnAtom, { laminateId: id, loadCaseId: `${id}-0` });
    expect((await check(store, "filled")).map((c) => c.variant.laminateId)).toEqual(["A", "B", "C", "D"]);
    store.set(comparisonLoadChoiceAtom, "own");
    store.set(removeColumnAtom, store.get(chosenColumnsAtom)[3].key);
    store.set(toggleColumnAtom, { laminateId: "A", loadCaseId: "A-1" });
    store.set(comparisonLoadChoiceAtom, "B-1");
    store.set(toggleColumnAtom, { laminateId: "A", loadCaseId: "A-2" });
    expect((await check(store, "removed")).map((c) => c.variant.laminateId)).toEqual(["B", "C"]);
  });

  it("has a result where the chosen load case was deleted", async () => {
    choose();
    store.set(removeLoadCaseAtom, { laminateId: "A", loadCaseId: "A-1" });
    expect((await check(store, "deleted")).map((c) => c.loadCaseName)).toEqual(["LF A0", "LF A2", "LF B0"]);
  });
});

/** Numbers that look random and are the same in every run. */
function dice(seed: number) {
  let state = seed;
  const next = () => {
    state = (state + 0x6d2b79f5) | 0;
    let x = Math.imul(state ^ (state >>> 15), 1 | state);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
  return { chance: (p: number) => next() < p, of: <T,>(list: readonly T[]): T => list[Math.floor(next() * list.length)] };
}

describe("whatever is chosen, in whatever order", () => {
  it("looks like the page opened just now", { timeout: 120_000 }, async () => {
    const sizes = new Set<number>();
    for (let seed = 1; seed <= 25; seed++) {
      localStorage.clear();
      store = project();
      const { chance, of } = dice(seed);
      const done: string[] = [];
      for (let step = 0; step < 16; step++) {
        const ids = store.get(laminateIdsAtom);
        const id = of(ids);
        const cases = loadCasesOf(store.get(laminateConfigFamily(id)));
        const loadCase = of(cases);
        const variant = { laminateId: id, loadCaseId: loadCase.id };
        const columns = store.get(chosenColumnsAtom);
        const actions: Record<string, () => void> = {
          // As the list offers it: laminates under one load, load cases else.
          tick: () => store.set(toggleColumnAtom, store.get(comparesLoadCasesAtom) ? variant : { ...variant, loadCaseId: cases[0].id }),
          add: () => store.set(addColumnAtom, variant),
          remove: () => columns.length > 0 && store.set(removeColumnAtom, of(columns).key),
          own: () => store.set(comparisonLoadChoiceAtom, "own"),
          load: () => store.set(comparisonLoadChoiceAtom, loadCase.id),
          open: () => store.set(comparisonLoadChoiceAtom, null),
          pin: () => {
            store.set(makeRoomAtom);
            store.set(addSnapshotAtom, takeSnapshot(`Stand ${step}`, store.get(laminateConfigFamily(id)), loadCase, store.get(materialsAtom), {}));
          },
          unpin: () => store.get(snapshotsAtom).length > 0 && store.set(removeSnapshotAtom, of(store.get(snapshotsAtom)).id),
          snapshot: () => store.get(snapshotsAtom).length > 0 && store.set(toggleColumnAtom, snapshotVariant(of(store.get(snapshotsAtom)).id)),
          turn: () => store.set(laminateConfigFamily(id), (c) => ({ ...c, layers: c.layers.map((l) => ({ ...l, angle: l.angle + 5 })) })),
          forget: () => (chance(0.5) ? store.set(removeLoadCaseAtom, variant) : ids.length > 2 && store.set(removeLaminateAtom, id)),
        };
        const name = of(["tick", "tick", "tick", "add", "remove", "own", "own", "load", "load", "load", "open", "pin", "unpin", "snapshot", "turn", "forget"]);
        actions[name]();
        done.push(`${name} ${id} ${loadCase.id}`);
        // Sometimes the next choice comes before the answer.
        if (chance(0.4)) continue;
        const what = `project ${seed}: ${done.join(", ")}`;
        const now = await check(store, what);
        sizes.add(now.length);
        expect(now.length, what).toBeLessThanOrEqual(MAX_VARIANTS);
        const fresh = reopened(store);
        await settled(fresh);
        expect(now, what).toEqual(fresh.get(compareColumnsAtom));
        expect(page(store), what).toBe(page(fresh));
        if (step > 12) expect(await reported(store), what).toEqual(now.map((c) => [c.laminateName, c.loadCaseName, reserveOf(c.verdict)]));
      }
    }
    expect([...sizes].sort()).toEqual([0, 1, 2, 3, 4]);
  });
});
