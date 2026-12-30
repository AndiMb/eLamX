import { beforeEach, describe, expect, it } from "vitest";
import { createStore } from "jotai";
import { emptyProject, loadProjectAtom } from "./projectAtoms";
import { cltRequestFamily } from "./derivedAtoms";
import { bucklingInputFamily, defaultBucklingInput } from "./bucklingAtoms";
import { activeLoadCaseFamily, laminateConfigFamily } from "./laminateAtoms";
import { DEFAULT_LAMINATE_ID as ID } from "../lib/constants";

// Opening a file whose laminate has the id of one already open - the same
// file again, or a later state of it - must not leave a result standing that
// was computed from the state before.
describe("opening a project over one with the same ids", () => {
  beforeEach(() => localStorage.clear());

  it("hands every derived atom the new laminate", () => {
    const store = createStore();
    const angles = () => store.get(cltRequestFamily(ID)).laminate.layers.map((l) => l.angle);
    const seen: number[][] = [];
    store.set(loadProjectAtom, emptyProject());
    store.sub(cltRequestFamily(ID), () => seen.push(angles()));
    store.sub(bucklingInputFamily(ID), () => {});
    const before = angles();

    const next = emptyProject();
    next.laminates[0].layers = next.laminates[0].layers.map((l) => ({ ...l, angle: 33 }));
    next.bucklings = { [ID]: { ...defaultBucklingInput(), length: 777 } };
    store.set(loadProjectAtom, next);

    expect(store.get(laminateConfigFamily(ID)).layers[0].angle).toBe(33);
    expect(before).not.toContain(33);
    expect(angles().every((a) => a === 33)).toBe(true);
    expect(seen.at(-1)).toEqual(angles());
    expect(store.get(activeLoadCaseFamily(ID)).id).toBe(next.laminates[0].loadCases[0].id);
    expect(store.get(bucklingInputFamily(ID)).length).toBe(777);
  });
});
