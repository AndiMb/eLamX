// A matrix keeps each value at the laminate and the load case it was computed
// for, whatever is chosen next.
import { createStore } from "jotai";
import { beforeEach, describe, expect, it } from "vitest";
import { defaultMaterial } from "../lib/constants";
import { defaultMatrix, type StudyDef } from "../lib/study/model";
import type { MatrixLayout } from "../lib/study/plan";
import { matrixValue } from "../lib/study/tables";
import { reserveOf } from "../lib/strengthVerdict";
import { caseVerdictsFamily } from "./knownReservesAtoms";
import { addLaminateAtom, defaultLoadCase, laminateConfigFamily } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";
import { studiesAtom } from "./studyAtoms";
import { runStudyAtom, studyPlanFamily, studyShownFamily, studyStaleFamily } from "./studyRunAtoms";

beforeEach(() => localStorage.clear());

const LOADS = { Zug: 400, Druck: -300, Schub: 50 };

async function setUp() {
  const store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m" }]);
  const ids = [0, 90].map((angle) => {
    const id = store.set(addLaminateAtom, "m") as string;
    store.set(laminateConfigFamily(id), (c) => ({
      ...c,
      layers: [{ ...c.layers[0], angle, thickness: 1 }],
      loadCases: Object.entries(LOADS).map(([name, n]) => ({
        ...defaultLoadCase(name),
        id: `${id}-${name}`,
        dofValues: name === "Schub" ? [0, 0, n, 0, 0, 0] : [n, 0, 0, 0, 0, 0],
      })),
    }));
    return id;
  });
  const choose = (names: (keyof typeof LOADS)[], laminates = ids) => {
    const matrix = { ...defaultMatrix(), laminates, loadCases: names.map((name) => ({ laminateId: ids[0], loadCaseId: `${ids[0]}-${name}` })) };
    const study: StudyDef = { id: "s", name: "M", kind: "matrix", matrix };
    store.set(studiesAtom, [study]);
  };
  /** What the page shows, by the names of its rows and columns. */
  const shown = () => {
    const { rows, cols } = store.get(studyPlanFamily("s"))!.layout as MatrixLayout;
    const run = store.get(studyShownFamily("s"))!;
    return Object.fromEntries(
      rows.flatMap((row, r) => cols.map((col, c) => [`${ids.indexOf(row.id)} ${col.label}`, matrixValue({ rows, cols } as MatrixLayout, run.points, r, c, "rf")])),
    );
  };
  const truth: Record<string, number | null> = {};
  for (const [i, id] of ids.entries()) {
    const cases = caseVerdictsFamily(id);
    await new Promise<void>((resolve) => {
      const look = () => store.get(cases).every((c) => c.verdict) && resolve();
      store.sub(cases, look);
      look();
    });
    for (const { loadCase, verdict } of store.get(cases)) truth[`${i} ${loadCase.name}`] = reserveOf(verdict);
  }
  return { store, ids, choose, shown, truth };
}

describe("a matrix after another choice", () => {
  it("shows no value under a load case it was not computed for", async () => {
    const { store, choose, shown, truth } = await setUp();
    expect(new Set(Object.values(truth)).size).toBeGreaterThan(4);
    choose(["Zug", "Schub"]);
    await store.set(runStudyAtom, "s");
    expect(shown()).toEqual({ "0 Zug": truth["0 Zug"], "0 Schub": truth["0 Schub"], "1 Zug": truth["1 Zug"], "1 Schub": truth["1 Schub"] });

    choose(["Druck", "Schub"]);
    expect(store.get(studyStaleFamily("s"))).toBe(true);
    expect(shown()).toEqual({ "0 Druck": null, "0 Schub": truth["0 Schub"], "1 Druck": null, "1 Schub": truth["1 Schub"] });
    const again = store.set(runStudyAtom, "s");
    // Also while it runs.
    expect(shown()["0 Druck"]).toBeNull();
    await again;
    expect(shown()).toEqual({ "0 Druck": truth["0 Druck"], "0 Schub": truth["0 Schub"], "1 Druck": truth["1 Druck"], "1 Schub": truth["1 Schub"] });
  });

  it("moves the values with their laminates", async () => {
    const { store, ids, choose, shown, truth } = await setUp();
    choose(["Zug"]);
    await store.set(runStudyAtom, "s");
    choose(["Zug"], [ids[1]]);
    expect(shown()).toEqual({ "1 Zug": truth["1 Zug"] });
    // Another load under the same name is another load case.
    store.set(laminateConfigFamily(ids[0]), (c) => ({ ...c, loadCases: c.loadCases.map((l) => ({ ...l, dofValues: l.dofValues.map((d) => 2 * d) })) }));
    expect(shown()).toEqual({ "1 Zug": null });
  });
});
