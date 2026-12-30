import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { beforeEach, describe, expect, it } from "vitest";
import { createStore } from "jotai";
import { emptyProject, filledCriteriaAtom, importNoticesAtom, loadProjectAtom, projectSnapshotAtom } from "./projectAtoms";
import { cltRequestFamily } from "./derivedAtoms";
import { bucklingInputFamily, defaultBucklingInput } from "./bucklingAtoms";
import { activeLoadCaseFamily, laminateConfigFamily } from "./laminateAtoms";
import { DEFAULT_LAMINATE_ID as ID } from "../lib/constants";
import { importProject } from "../lib/projectFile";

const REFERENCE = readFileSync(fileURLToPath(new URL("../../../elamx-core/core/tests/golden/reference.elamx", import.meta.url)), "utf8");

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

  it("leaves no optimisation of the one before", async () => {
    const store = createStore();
    store.set(loadProjectAtom, await importProject(REFERENCE));
    expect(store.get(projectSnapshotAtom).optimization?.name).toBe("GM-Opt-SDA");
    store.set(loadProjectAtom, emptyProject());
    expect(store.get(projectSnapshotAtom).optimization).toBeUndefined();
  });

  it("says that values were filled in only for a criterion that is used", async () => {
    const store = createStore();
    const project = await importProject(REFERENCE);
    const missing = () => store.get(importNoticesAtom).filter((n) => n.kind === "missing_parameters");
    store.set(loadProjectAtom, project);
    expect(missing()).toEqual([{ kind: "missing_parameters", materials: ["GM-CFK-UD"], criteria: ["rotem"] }]);
    expect(store.get(filledCriteriaAtom)["GM-CFK-UD"]).toEqual(["rotem"]);

    const [first, ...others] = project.laminates;
    const { id: materialId } = project.materials.find((m) => m.name === "GM-GFK-UD")!;
    const layers = [{ ...first.layers[0], materialId, criterionId: "rotem" as const }, ...first.layers.slice(1)];
    store.set(loadProjectAtom, { ...project, laminates: [{ ...first, layers }, ...others] });
    expect(missing()).toEqual([{ kind: "missing_parameters", materials: ["GM-CFK-UD", "GM-GFK-UD"], criteria: ["rotem"] }]);
  });
});
