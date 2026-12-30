import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { createStore } from "jotai";
import {
  checkpointHistory,
  historyAtom,
  historyStep,
  installHistory,
  redoLabel,
  redoProject,
  undoLabel,
  undoProject,
} from "./index";
import {
  emptyProject,
  loadProjectAtom,
  newProjectAtom,
  projectFilePathAtom,
  projectNameAtom,
  projectSnapshotV2Atom,
} from "../../store/projectAtoms";
import { laminateConfigFamily, laminateIdsAtom } from "../../store/laminateAtoms";
import { bucklingInputFamily, bucklingStorageKey, defaultBucklingInput } from "../../store/bucklingAtoms";
import { DEFAULT_LAMINATE_ID, defaultFibre, defaultMaterial, defaultMatrix, defaultMicroMechanics } from "../constants";
import { materialsAtom } from "../../store/materialsAtoms";
import { fibresAtom, matricesAtom, recomputeMicromechanicsAtom } from "../../store/micromechanicsAtoms";

let clock = 0;
let inField = false;
let stop: (() => void) | null = null;

function setup() {
  localStorage.clear();
  const store = createStore();
  store.set(loadProjectAtom, emptyProject());
  stop = installHistory(store, { now: () => clock, fieldActive: () => inField });
  return store;
}

const lam = DEFAULT_LAMINATE_ID;

function setAngle(store: ReturnType<typeof createStore>, angle: number) {
  const config = store.get(laminateConfigFamily(lam));
  store.set(laminateConfigFamily(lam), {
    ...config,
    layers: config.layers.map((l, i) => (i === 0 ? { ...l, angle } : l)),
  });
}

const angle = (store: ReturnType<typeof createStore>) => store.get(laminateConfigFamily(lam)).layers[0].angle;

describe("die Historie am Store", () => {
  beforeEach(() => {
    clock = 1_000_000;
    inField = false;
  });
  afterEach(() => {
    stop?.();
    stop = null;
  });

  it("nimmt eine Änderung zurück und stellt sie wieder her", () => {
    const store = setup();
    setAngle(store, 30);
    clock += 5000;
    setAngle(store, 60);
    expect(angle(store)).toBe(60);

    expect(undoProject()).toBe(true);
    expect(angle(store)).toBe(30);
    expect(undoProject()).toBe(true);
    expect(angle(store)).toBe(0);
    expect(undoProject()).toBe(false);

    expect(redoProject()).toBe(true);
    expect(redoProject()).toBe(true);
    expect(angle(store)).toBe(60);
    expect(redoProject()).toBe(false);
  });

  it("zeichnet das Zurücksetzen selbst nicht auf", () => {
    const store = setup();
    setAngle(store, 30);
    undoProject();
    const h = store.get(historyAtom)!;
    expect(h.past).toHaveLength(0);
    expect(h.future).toHaveLength(1);
  });

  it("macht Tippen in einem Feld zu einem Schritt bis zum Checkpoint", () => {
    const store = setup();
    inField = true;
    setAngle(store, 4);
    clock += 3000;
    setAngle(store, 45);
    checkpointHistory();
    clock += 10;
    setAngle(store, 50);
    expect(store.get(historyAtom)!.past).toHaveLength(2);
    undoProject();
    expect(angle(store)).toBe(45);
    undoProject();
    expect(angle(store)).toBe(0);
  });

  it("hinterlässt keinen Schritt, wenn ein Feld seine Eingabe zurücknimmt", () => {
    const store = setup();
    inField = true;
    setAngle(store, 1);
    setAngle(store, 10);
    expect(store.get(historyAtom)!.past).toHaveLength(1);
    setAngle(store, 0);
    expect(store.get(historyAtom)!.past).toHaveLength(0);
    setAngle(store, 5);
    undoProject();
    expect(angle(store)).toBe(0);
  });

  it("benennt einen Schritt mit einem Label und bündelt ihn", () => {
    const store = setup();
    historyStep("Lagen verschoben", () => {
      setAngle(store, 10);
      setAngle(store, 20);
    });
    const h = store.get(historyAtom)!;
    expect(undoLabel(h)).toBe("Lagen verschoben");
    expect(h.past).toHaveLength(1);
    // The next edit is a step of its own, even straight away.
    setAngle(store, 30);
    expect(store.get(historyAtom)!.past).toHaveLength(2);
    undoProject();
    expect(redoLabel(store.get(historyAtom)!)).not.toBe("Lagen verschoben");
  });

  /// The snapshot has to depend on a module input that nothing was stored
  /// for yet, or configuring a module would be invisible to undo.
  it("sieht, wenn ein Modul zum ersten Mal eingerichtet wird", () => {
    const store = setup();
    expect(localStorage.getItem(bucklingStorageKey(lam))).toBeNull();
    store.set(bucklingInputFamily(lam), { ...defaultBucklingInput(), length: 800 });
    expect(store.get(historyAtom)!.past).toHaveLength(1);
    undoProject();
    expect(localStorage.getItem(bucklingStorageKey(lam))).toBeNull();
    expect(store.get(projectSnapshotV2Atom).modules[lam].buckling).toBeNull();
  });

  it("nimmt das Öffnen und ein neues Projekt als einen Schritt zurück", () => {
    const store = setup();
    store.set(projectNameAtom, "Meins");
    store.set(projectFilePathAtom, "C:/meins.elamx");
    setAngle(store, 30);
    // Straight away and in a field: still a step of its own.
    inField = true;
    const file = emptyProject();
    file.laminates = [{ ...file.laminates[0], id: "from-file" }];
    store.set(loadProjectAtom, file);
    store.set(projectNameAtom, "Datei");
    store.set(projectFilePathAtom, "C:/datei.elamx");
    expect(store.get(historyAtom)!.past).toHaveLength(2);

    expect(undoProject()).toBe(true);
    expect(angle(store)).toBe(30);
    // Saving now must write to the file this work came from.
    expect(store.get(projectNameAtom)).toBe("Meins");
    expect(store.get(projectFilePathAtom)).toBe("C:/meins.elamx");
    expect(redoProject()).toBe(true);
    expect(store.get(laminateIdsAtom)).toEqual(["from-file"]);
    expect(store.get(projectFilePathAtom)).toBe("C:/datei.elamx");
    undoProject();

    store.set(newProjectAtom);
    expect(angle(store)).toBe(0);
    expect(store.get(projectFilePathAtom)).toBeNull();
    undoProject();
    expect(angle(store)).toBe(30);
    expect(store.get(projectFilePathAtom)).toBe("C:/meins.elamx");
    undoProject();
    expect(angle(store)).toBe(0);
  });

  it("hat nach dem Öffnen einer Datei genau diesen Schritt", () => {
    const store = setup();
    setAngle(store, 30);
    const file = emptyProject();
    // As importProject builds it: a name the file did not have is undefined,
    // and gone once the laminate has been through storage.
    file.laminates = [{ ...file.laminates[0], id: "from-file", analyses: undefined, carryOver: { bucklingName: "B", cutoutName: undefined } }];
    store.set(loadProjectAtom, file);
    store.get(laminateConfigFamily("from-file"));
    expect(store.get(historyAtom)?.past).toHaveLength(2);
    expect(undoProject()).toBe(true);
    expect(angle(store)).toBe(30);
  });

  it("nimmt mit einem Faservolumenanteil zurück, was daraus berechnet wurde", async () => {
    const store = setup();
    store.set(fibresAtom, [defaultFibre("f", "Faser")]);
    store.set(matricesAtom, [defaultMatrix("x", "Matrix")]);
    const micro = { ...defaultMaterial(), id: "mm", micro: defaultMicroMechanics("f", "x") };
    store.set(materialsAtom, [micro]);
    await store.set(recomputeMicromechanicsAtom);
    checkpointHistory();
    const start = store.get(materialsAtom);
    const steps = store.get(historyAtom)!.past.length;
    const setPhi = async (phi: number) => {
      store.set(materialsAtom, (ms) => ms.map((m) => ({ ...m, micro: { ...m.micro!, phi } })));
      await store.set(recomputeMicromechanicsAtom);
    };
    inField = true;
    await setPhi(0.4);
    expect(store.get(materialsAtom)[0].e_par).not.toBe(start[0].e_par);
    expect(store.get(historyAtom)!.past).toHaveLength(steps + 1);
    undoProject();
    await store.set(recomputeMicromechanicsAtom);
    expect(store.get(materialsAtom)).toEqual(start);
    expect(store.get(historyAtom)!.future).toHaveLength(1);
    // Typed and taken back.
    await setPhi(0.4);
    await setPhi(start[0].micro!.phi);
    expect(store.get(historyAtom)!.past).toHaveLength(steps);
  });

  it("macht auch das erste Tippen nach dem Öffnen zu einem Schritt", () => {
    const store = setup();
    const file = emptyProject();
    file.laminates = [{ ...file.laminates[0], carryOver: { bucklingName: "B", cutoutName: undefined } }];
    store.set(loadProjectAtom, file);
    const opened = store.get(historyAtom)!.past.length;
    inField = true;
    // Through storage, as a write to it hands them back.
    const typed = (value: number) => {
      setAngle(store, value);
      store.set(laminateConfigFamily(lam), JSON.parse(JSON.stringify(store.get(laminateConfigFamily(lam)))));
    };
    typed(4);
    typed(45);
    expect(store.get(historyAtom)!.past).toHaveLength(opened + 1);
    undoProject();
    expect(angle(store)).toBe(0);
  });
});
