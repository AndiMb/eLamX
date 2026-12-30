import { beforeEach, describe, expect, it } from "vitest";
import { createStore } from "jotai";
import { RESET } from "jotai/utils";
import { hiddenCalculationsFamily, laminateCalculationsFamily, placeAtom, seedExampleAtom, startedAtom } from "./workspaceAtoms";
import {
  addAnalysisAtom,
  analysesOf,
  listedInputFamily,
  removeAnalysisAtom,
  renameAnalysisAtom,
  selectAnalysisAtom,
} from "./analysisAtoms";
import { LISTED_KINDS, type ListedKind } from "./analyses";
import { bucklingInputFamily } from "./bucklingAtoms";
import { duplicateLaminateAtom, laminateConfigFamily, laminateIdsAtom, laminateStorageKey } from "./laminateAtoms";
import { emptyProject, loadProjectAtom, projectSnapshotAtom } from "./projectAtoms";
import { historyStep, installHistory, undoProject } from "../lib/history";
import { exportProject, importProject } from "../lib/projectFile";
import { DEFAULT_LAMINATE_ID } from "../lib/constants";

const ID = DEFAULT_LAMINATE_ID;

describe("the calculations of a laminate", () => {
  const label = "Plattenbeulen";
  const buckling = { kind: "buckling" as const, ownerId: ID };
  let store: ReturnType<typeof createStore>;
  const listed = () => store.get(laminateCalculationsFamily(ID)).map((e) => `${e.kind} ${e.index} ${e.name}`);
  const lengths = () => store.get(analysesOf("buckling", ID)).map((e) => (e.input as { length: number }).length);
  const setLength = (length: number) => store.set(bucklingInputFamily(ID), (input) => ({ ...input, length }));

  beforeEach(() => {
    localStorage.clear();
    store = createStore();
    store.set(loadProjectAtom, emptyProject());
  });

  it("are the ones it has, and the ones a saved file would hold", () => {
    const seen: string[][] = [];
    store.sub(laminateCalculationsFamily(ID), () => seen.push(listed()));
    expect(listed()).toEqual([]);
    store.set(addAnalysisAtom, { ...buckling, label });
    expect(Object.keys(store.get(projectSnapshotAtom).bucklings)).toEqual([ID]);
    store.set(removeAnalysisAtom, { ...buckling, index: 0 });
    expect(Object.keys(store.get(projectSnapshotAtom).bucklings)).toEqual([]);
    // Both changes reached a subscriber - the tree.
    expect(seen.slice(-2)).toEqual([["buckling 0 "], []]);
  });

  it("are saved from the first edit on, however they came to be", () => {
    store.sub(projectSnapshotAtom, () => {});
    expect(store.get(projectSnapshotAtom).bucklings).toEqual({});
    setLength(700);
    expect(store.get(projectSnapshotAtom).bucklings[ID]?.length).toBe(700);
  });

  it("can be several of one kind, and the page works on the open one", () => {
    store.set(addAnalysisAtom, { ...buckling, label });
    setLength(700);
    store.set(addAnalysisAtom, { ...buckling, label });
    setLength(800);
    store.set(addAnalysisAtom, { ...buckling, label, from: 0 });
    expect(listed()).toEqual(["buckling 0 ", "buckling 1 Plattenbeulen 2", "buckling 2 Plattenbeulen 3"]);
    expect(lengths()).toEqual([700, 800, 700]);

    store.set(selectAnalysisAtom, { ...buckling, index: 1 });
    expect(store.get(bucklingInputFamily(ID)).length).toBe(800);
    setLength(850);
    expect(lengths()).toEqual([700, 850, 700]);
  });

  it("move up when the first is deleted, and the open one stays open", () => {
    store.set(addAnalysisAtom, { ...buckling, label });
    setLength(700);
    store.set(addAnalysisAtom, { ...buckling, label });
    setLength(800);
    store.set(removeAnalysisAtom, { ...buckling, index: 0 });
    expect(listed()).toEqual(["buckling 0 Plattenbeulen 2"]);
    expect(store.get(bucklingInputFamily(ID)).length).toBe(800);
    // Beyond the end nothing is open; the first is.
    store.set(selectAnalysisAtom, { ...buckling, index: 7 });
    expect(store.get(bucklingInputFamily(ID)).length).toBe(800);
  });

  it("keep what the file has on them and nobody here knows, whichever is first", () => {
    const unknown = (name: string) => ({ attributes: [{ name, value: "1" }], elements: [], inside: [] }) as never;
    store.set(addAnalysisAtom, { ...buckling, label });
    store.set(addAnalysisAtom, { ...buckling, label });
    store.set(laminateConfigFamily(ID), (c) => ({
      ...c,
      carryOver: {
        ...c.carryOver,
        bucklingUnknown: unknown("a"),
        extraBucklings: (c.carryOver?.extraBucklings ?? []).map((e) => ({ ...(e as object), unknown: unknown("b") })),
      },
    }));
    const kept = () => store.get(analysesOf("buckling", ID)).map((e) => e.unknown?.attributes?.[0].name);
    store.set(renameAnalysisAtom, { ...buckling, index: 0, name: "x" });
    setLength(700);
    expect(kept()).toEqual(["a", "b"]);
    store.set(removeAnalysisAtom, { ...buckling, index: 0 });
    expect(kept()).toEqual(["b"]);
    expect(store.get(laminateConfigFamily(ID)).carryOver?.bucklingUnknown).toEqual(unknown("b"));
  });

  it("are renamed, and all of it can be undone", () => {
    const stop = installHistory(store, { now: () => 0, fieldActive: () => false });
    historyStep("a", () => store.set(addAnalysisAtom, { ...buckling, label }));
    historyStep("b", () => store.set(addAnalysisAtom, { ...buckling, label }));
    historyStep("c", () => store.set(renameAnalysisAtom, { ...buckling, index: 0, name: "Rand fest" }));
    setLength(900);
    expect(listed()).toEqual(["buckling 0 Rand fest", "buckling 1 Plattenbeulen 2"]);
    expect(lengths()[1]).toBe(900);
    undoProject();
    expect(lengths()[1]).toBe(500);
    undoProject();
    expect(listed()[0]).toBe("buckling 0 ");
    undoProject();
    expect(listed()).toEqual(["buckling 0 "]);
    undoProject();
    expect(listed()).toEqual([]);
    stop();
  });

  it("go into a file and come back, each with its name and input", async () => {
    store.set(addAnalysisAtom, { ...buckling, label });
    setLength(700);
    store.set(renameAnalysisAtom, { ...buckling, index: 0, name: "Rand gelenkig" });
    store.set(addAnalysisAtom, { ...buckling, label });
    setLength(800);
    store.set(addAnalysisAtom, { kind: "cutout", ownerId: ID, label: "Ausschnitt" });
    const xml = await exportProject(store.get(projectSnapshotAtom));

    const reopened = createStore();
    reopened.set(loadProjectAtom, await importProject(xml));
    const id = reopened.get(laminateIdsAtom)[0];
    expect(reopened.get(analysesOf("buckling", id)).map((e) => [e.name, (e.input as { length: number }).length])).toEqual([
      ["Rand gelenkig", 700],
      ["Plattenbeulen", 800],
    ]);
    expect(reopened.get(analysesOf("cutout", id))).toHaveLength(1);
  });

  it("stay with the original when the laminate is copied, as in eLamX", () => {
    store.set(addAnalysisAtom, { ...buckling, label });
    store.set(addAnalysisAtom, { ...buckling, label });
    const copy = store.set(duplicateLaminateAtom, ID);
    expect(store.get(laminateCalculationsFamily(copy))).toEqual([]);
  });

  it("counts what a file holds and this version does not know", () => {
    expect(store.get(hiddenCalculationsFamily(ID))).toBe(0);
    store.set(laminateConfigFamily(ID), (c) => ({ ...c, carryOver: { extraBucklings: [], unsupportedModules: [{}, {}] } }));
    expect(store.get(hiddenCalculationsFamily(ID))).toBe(2);
  });
});

describe("a kind kept in a list", () => {
  const kind: ListedKind<{ width: number }> = {
    id: "boltedJoint",
    scope: "laminate",
    fileKey: null,
    defaultInput: () => ({ width: 25 }),
  };

  it("has the same lists, through the atom its page edits", () => {
    localStorage.clear();
    const store = createStore();
    store.set(loadProjectAtom, emptyProject());
    const input = listedInputFamily(kind);
    expect(store.get(input(ID)).width).toBe(25);
    expect(store.get(analysesOf("boltedJoint", ID))).toHaveLength(0);
    store.set(input(ID), (previous) => ({ width: previous.width + 5 }));
    expect(store.get(analysesOf("boltedJoint", ID))).toEqual([{ name: "", input: { width: 30 } }]);
    expect(store.get(laminateConfigFamily(ID)).analyses?.boltedJoint).toHaveLength(1);
    store.set(input(ID), RESET);
    expect(store.get(analysesOf("boltedJoint", ID))).toHaveLength(0);
  });

  it("names what the core writes to a file, or says that nothing does", async () => {
    const snapshot = emptyProject();
    for (const each of LISTED_KINDS) {
      if (each.fileKey === null || each.defaultInput === null) continue;
      const entries = { [each.id]: [{ name: "x", input: each.defaultInput() }] };
      if (each.scope === "project") snapshot.analyses = { ...snapshot.analyses, ...entries };
      else snapshot.laminates[0].analyses = { ...snapshot.laminates[0].analyses, ...entries };
    }
    const reopened = await importProject(await exportProject(snapshot));
    expect(reopened.analyses ?? {}).toEqual(snapshot.analyses ?? {});
    expect(reopened.laminates[0].analyses ?? {}).toEqual(snapshot.laminates[0].analyses ?? {});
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
