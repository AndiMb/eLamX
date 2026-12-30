// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// Two ways to lose a project: one too large for the browser's storage opened
// over it, and a second window that opens another one.

// The browser's own storage, with its limit and its events, in place of the
// plain one the other tests have.
const { window: page } = (globalThis as unknown as { jsdom: { window: Window & { Storage: typeof Storage } } }).jsdom;
Object.defineProperty(globalThis, "localStorage", { value: page.localStorage, configurable: true });

/** What the other windows get to hear, delivered when the test says so. */
let events: { key: string; newValue: string | null }[] = [];
const deliver = () => {
  const due = events;
  events = [];
  for (const event of due) window.dispatchEvent(new StorageEvent("storage", { ...event, storageArea: localStorage }));
};

beforeEach(() => {
  localStorage.clear();
  const { setItem, removeItem } = page.Storage.prototype;
  vi.spyOn(page.Storage.prototype, "setItem").mockImplementation(function (this: Storage, key, value) {
    setItem.call(this, key, value);
    events.push({ key, newValue: value });
  });
  vi.spyOn(page.Storage.prototype, "removeItem").mockImplementation(function (this: Storage, key) {
    removeItem.call(this, key);
    events.push({ key, newValue: null });
  });
  events = [];
});
afterEach(() => vi.restoreAllMocks());

/** A window: the modules of its own, the storage of all. */
async function openWindow() {
  vi.resetModules();
  const { loadCatalog } = await import("../i18n");
  await loadCatalog("en");
  const project = await import("./projectAtoms");
  const history = await import("../lib/history");
  const { laminateConfigFamily, laminateIdsAtom, addLaminateAtom, deleteLaminate } = await import("./laminateAtoms").then((m) => ({
    ...m,
    deleteLaminate: project.deleteLaminateAtom,
  }));
  const { createStore } = await import("jotai");
  const store = createStore();
  history.installHistory(store);
  const laminates = () =>
    store.get(laminateIdsAtom).map((id) => {
      const { name, layers } = store.get(laminateConfigFamily(id));
      return `${name}: ${layers.length}`;
    });
  return { store, project, history, laminates, add: () => store.set(addLaminateAtom), remove: (id: string) => store.set(deleteLaminate, id) };
}
type Session = Awaited<ReturnType<typeof openWindow>>;

function projectOf({ project }: Session, name: string, laminates: number, plies: number) {
  const empty = project.emptyProject();
  const layer = empty.laminates[0].layers[0];
  return {
    ...empty,
    laminates: Array.from({ length: laminates }, (_, i) => ({
      ...empty.laminates[0],
      id: `${name}-${i}`,
      name: `${name} ${i}`,
      layers: Array.from({ length: plies }, (_, k) => ({ ...layer, id: `${name}-${i}-${k}` })),
    })),
  };
}

const stored = () => Object.fromEntries(Object.keys(localStorage).map((key) => [key, localStorage.getItem(key)]));

describe("opening a project that does not fit", () => {
  it("leaves the open one as it was, on the screen and in the storage", async () => {
    const window = await openWindow();
    window.store.set(window.project.loadProjectAtom, projectOf(window, "A", 5, 3));
    const before = stored();
    const steps = window.store.get(window.history.historyAtom)!.past.length;
    expect(() => window.store.set(window.project.loadProjectAtom, projectOf(window, "B", 200, 600))).toThrow(/quota/i);
    expect(window.laminates()).toEqual([0, 1, 2, 3, 4].map((i) => `A ${i}: 3`));
    expect(stored()).toEqual(before);
    expect(window.store.get(window.history.historyAtom)!.past).toHaveLength(steps);

    // A reload shows the same.
    expect((await openWindow()).laminates()).toEqual([0, 1, 2, 3, 4].map((i) => `A ${i}: 3`));
  });
});

describe("two windows", () => {
  it("cannot undo into a project that another window has replaced", async () => {
    const one = await openWindow();
    one.store.set(one.project.loadProjectAtom, projectOf(one, "A", 3, 2));
    events = [];
    const two = await openWindow();
    two.store.set(two.project.loadProjectAtom, projectOf(two, "B", 2, 4));
    deliver();
    expect(one.laminates()).toEqual(["B 0: 4", "B 1: 4"]);
    expect(one.store.get(one.project.foreignProjectAtom)).toBe(true);
    expect(one.history.undoProject()).toBe(false);
    deliver();
    expect(one.laminates()).toEqual(["B 0: 4", "B 1: 4"]);
    expect(two.laminates()).toEqual(["B 0: 4", "B 1: 4"]);
    // The window that opened it can go back, and both show it.
    expect(two.history.undoProject()).toBe(true);
    deliver();
    expect(two.laminates()).toEqual(["A 0: 2", "A 1: 2", "A 2: 2"]);
    expect(one.laminates()).toEqual(["A 0: 2", "A 1: 2", "A 2: 2"]);
    expect((await openWindow()).laminates()).toEqual(["A 0: 2", "A 1: 2", "A 2: 2"]);
  });

  it("leaves no empty laminates when both change something before either hears of it", async () => {
    const one = await openWindow();
    one.store.set(one.project.loadProjectAtom, projectOf(one, "A", 3, 2));
    const two = await openWindow();
    events = [];
    two.store.set(two.project.loadProjectAtom, projectOf(two, "B", 2, 4));
    one.add();
    deliver();
    for (const window of [one, two, await openWindow()]) expect(window.laminates()).toEqual(["B 0: 4", "B 1: 4"]);

    // The same project in both: one deletes, the other adds.
    two.remove("B-1");
    one.add();
    deliver();
    deliver();
    for (const window of [one, two, await openWindow()]) expect(window.laminates().filter((l) => l.endsWith(": 0"))).toEqual([]);
  });

  it("brings a laminate back whole that the other window has deleted", async () => {
    const one = await openWindow();
    one.store.set(one.project.loadProjectAtom, projectOf(one, "A", 3, 2));
    const two = await openWindow();
    events = [];
    two.remove("A-1");
    deliver();
    expect(one.laminates()).toEqual(["A 0: 2", "A 2: 2"]);
    expect(one.history.undoProject()).toBe(true);
    deliver();
    for (const window of [one, two, await openWindow()]) expect(window.laminates()).toEqual(["A 0: 2", "A 1: 2", "A 2: 2"]);
  });
});
