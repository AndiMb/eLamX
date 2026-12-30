import { beforeEach, expect, it, vi } from "vitest";

// A reload - by the reader, by the browser that dropped a tab in the
// background, or for a new version - may not cost anything of the project.
beforeEach(() => localStorage.clear());

/** The store as a page that has just been loaded has it. */
async function load() {
  vi.resetModules();
  const { loadCatalog } = await import("../i18n");
  await loadCatalog("en");
  const atoms = await import("./projectAtoms");
  const { createStore } = await import("jotai");
  return { store: createStore(), atoms };
}

it("keeps what the file held and this version only passes through", async () => {
  const before = await load();
  const project = {
    ...before.atoms.emptyProject(),
    version: "3",
    unsupportedSections: ["<doe name='from the desktop'/>"],
    extraOptimizations: [{ name: "second search" }],
    unsupportedSandwiches: ["<sandwich name='of a later version'/>"],
    unknown: { materials: { attributes: [{ name: "colour", value: "red" }] } },
  } as ReturnType<typeof before.atoms.emptyProject>;
  before.store.set(before.atoms.loadProjectAtom, project);
  before.store.set(before.atoms.projectNameAtom, "wing");

  const after = await load();
  const snapshot = after.store.get(after.atoms.projectSnapshotAtom);
  expect(snapshot.unsupportedSections).toEqual(project.unsupportedSections);
  expect(snapshot.extraOptimizations).toEqual(project.extraOptimizations);
  expect(snapshot.unsupportedSandwiches).toEqual(project.unsupportedSandwiches);
  expect(snapshot.unknown).toEqual(project.unknown);
  expect(snapshot.version).toBe("3");
  expect(after.store.get(after.atoms.projectNameAtom)).toBe("wing");
  // Not where it came from: see projectFilePathAtom.
  expect(after.store.get(after.atoms.projectFilePathAtom)).toBeNull();

  after.store.set(after.atoms.newProjectAtom);
  const fresh = await load();
  expect(fresh.store.get(fresh.atoms.projectSnapshotAtom).unsupportedSections).toEqual([]);
  expect(fresh.store.get(fresh.atoms.projectNameAtom)).toBe("eLamX");
});
