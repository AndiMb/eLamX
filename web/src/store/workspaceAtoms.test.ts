import { beforeEach, describe, expect, it } from "vitest";
import { createStore } from "jotai";
import {
  attachModuleAtom,
  attachedModulesFamily,
  detachModuleAtom,
  hiddenCalculationsFamily,
  placeAtom,
  seedExampleAtom,
  startedAtom,
} from "./workspaceAtoms";
import { laminateConfigFamily, laminateIdsAtom, laminateStorageKey } from "./laminateAtoms";
import { projectSnapshotAtom } from "./projectAtoms";
import { DEFAULT_LAMINATE_ID } from "../lib/constants";

const ID = DEFAULT_LAMINATE_ID;

describe("the calculations of a laminate", () => {
  beforeEach(() => {
    localStorage.clear();
    laminateConfigFamily.remove(ID);
    attachedModulesFamily.remove(ID);
  });

  it("are the ones it has, and the ones a saved file would hold", () => {
    const store = createStore();
    const seen: string[][] = [];
    store.sub(attachedModulesFamily(ID), () => seen.push(store.get(attachedModulesFamily(ID))));
    expect(store.get(attachedModulesFamily(ID))).toEqual([]);

    store.set(attachModuleAtom, { laminateId: ID, moduleId: "buckling" });
    expect(store.get(attachedModulesFamily(ID))).toEqual(["buckling"]);
    expect(Object.keys(store.get(projectSnapshotAtom).bucklings)).toEqual([ID]);

    store.set(detachModuleAtom, { laminateId: ID, moduleId: "buckling" });
    expect(store.get(attachedModulesFamily(ID))).toEqual([]);
    // Both changes reached a subscriber - the tree.
    expect(seen.slice(-2)).toEqual([["buckling"], []]);
  });

  it("counts what a file holds and this version does not show", () => {
    const store = createStore();
    expect(store.get(hiddenCalculationsFamily(ID))).toBe(0);
    store.set(laminateConfigFamily(ID), (c) => ({ ...c, carryOver: { extraBucklings: [{}, {}], extraCutouts: [{}] } }));
    expect(store.get(hiddenCalculationsFamily(ID))).toBe(3);
  });
});

describe("the place to return to", () => {
  it("falls back to a laminate that exists", () => {
    localStorage.clear();
    const store = createStore();
    store.set(placeAtom, { laminateId: "gone", moduleId: "buckling" });
    expect(store.get(placeAtom)).toEqual({ laminateId: ID, moduleId: "clt" });
    store.set(laminateIdsAtom, []);
    expect(store.get(placeAtom)).toBeNull();
  });
});

describe("the example", () => {
  beforeEach(() => {
    localStorage.clear();
    laminateConfigFamily.remove(ID);
  });

  it("fills an untouched first session", () => {
    const store = createStore();
    store.set(seedExampleAtom);
    expect(store.get(laminateConfigFamily(ID)).layers.map((l) => l.angle)).toEqual([0, 45, -45, 90]);
  });

  it("never replaces a laminate someone left", () => {
    localStorage.setItem(laminateStorageKey(ID), JSON.stringify({ id: ID }));
    const store = createStore();
    const before = store.get(laminateConfigFamily(ID));
    store.set(seedExampleAtom);
    expect(store.get(laminateConfigFamily(ID))).toBe(before);
    expect(store.get(startedAtom)).toBe(true);
  });
});
