import { describe, expect, it } from "vitest";
import { createStore } from "jotai";
import { compareValues, comparable, directionOf } from "./direction";
import { keyFiguresOf, snapshotCltRequest, takeSnapshot, withoutUnknownReserve } from "./snapshot";
import { defaultMaterial } from "../constants";
import { buildCltRequest, columnKey, laminateDtoOf, variantResponseFamily } from "../../store/derivedAtoms";
import {
  addLaminateAtom,
  defaultLaminateConfig,
  laminateConfigFamily,
  laminateIdsAtom,
  removeLaminateAtom,
} from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import {
  addSnapshotAtom,
  comparisonVariantsAtom,
  removeSnapshotAtom,
  SNAPSHOTS_STORAGE_KEY,
  snapshotsAtom,
  snapshotVariant,
} from "../../store/comparisonAtoms";
import { elamx } from "../wasm";
import { importProject, exportProject } from "../projectFile";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { CltResponse } from "../types";

describe("which way is better", () => {
  it("higher for reserve factors, stiffness, buckling and frequency; lower for mass and deflection", () => {
    expect(compareValues(directionOf("minRf"), 1.4, 1.2)).toBe("better");
    expect(compareValues(directionOf("ex_simple"), 40000, 50000)).toBe("worse");
    expect(compareValues(directionOf("bucklingFactor"), 2, 1)).toBe("better");
    expect(compareValues(directionOf("fundamentalFrequency"), 80, 90)).toBe("worse");
    expect(compareValues(directionOf("areaWeight"), 1e-6, 2e-6)).toBe("better");
    expect(compareValues(directionOf("maxDeflection"), 3, 2)).toBe("worse");
    expect(compareValues(directionOf("failedPlies"), 0, 2)).toBe("better");
  });

  it("says nothing for inputs, rounding noise or a missing value", () => {
    expect(compareValues(directionOf("stack"), 1, 2)).toBe("neutral");
    expect(compareValues(directionOf("minRf"), 1.2, 1.2 * (1 + 1e-12))).toBe("same");
    expect(compareValues(directionOf("minRf"), null, 1)).toBe("neutral");
  });

  it("judges a deflection by its magnitude", () => {
    expect(compareValues(directionOf("maxDeflection"), comparable("maxDeflection", -3), comparable("maxDeflection", 1))).toBe("worse");
  });
});

describe("a snapshot", () => {
  const material = { ...defaultMaterial(), id: "cfk" };

  it("keeps its own copy and computes the same after the laminate is changed and deleted", async () => {
    const store = createStore();
    store.set(materialsAtom, [material, { ...defaultMaterial(), id: "unused", name: "unused" }]);
    const id = store.set(addLaminateAtom, "cfk");
    const config = store.get(laminateConfigFamily(id));
    const loadCase = { ...config.loadCases[0], dofValues: [1000, 0, 0, 0, 0, 0] };
    const before = JSON.parse(
      await elamx.compute_clt(JSON.stringify(buildCltRequest(laminateDtoOf(config), { cfk: material }, loadCase))),
    ) as CltResponse;
    const snapshot = takeSnapshot("Stand 1", config, loadCase, store.get(materialsAtom), keyFiguresOf(before, [material]));
    // Only the materials the stack uses are copied.
    expect(snapshot.materials.map((m) => m.id)).toEqual(["cfk"]);
    expect(snapshot.key_figures.min_rf).toBeGreaterThan(0);
    store.set(addSnapshotAtom, snapshot);
    expect(store.get(comparisonVariantsAtom)).toContainEqual(snapshotVariant(snapshot.id));

    // The laminate is edited, its material weakened, and then it is deleted.
    store.set(laminateConfigFamily(id), { ...config, layers: config.layers.map((l) => ({ ...l, angle: 45 })) });
    store.set(materialsAtom, [{ ...material, r_par_ten: 1 }]);
    store.set(removeLaminateAtom, id);
    expect(store.get(laminateIdsAtom)).not.toContain(id);

    const now = await store.get(variantResponseFamily(columnKey(snapshotVariant(snapshot.id))));
    expect(now?.layer_results).toEqual(before.layer_results);
    expect(now?.engineering_constants).toEqual(before.engineering_constants);
  });

  it("records no reserve factor without strengths, also where an older one has 0", async () => {
    const bare = { ...material, r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 };
    const config = defaultLaminateConfig("l", "L", "cfk");
    const request = buildCltRequest(laminateDtoOf(config), { cfk: bare }, config.loadCases[0]);
    const clt = JSON.parse(await elamx.compute_clt(JSON.stringify(request))) as CltResponse;
    // What the core before 3.3 answered.
    for (const layer of clt.layer_results) layer.rr_lower.minimal_reserve_factor = 0;
    expect(keyFiguresOf(clt, [bare])).not.toHaveProperty("min_rf");
    expect(keyFiguresOf(clt, [bare]).ex).toBeGreaterThan(0);

    const old = takeSnapshot("S", config, config.loadCases[0], [bare], { min_rf: 0, ex: 1 });
    expect(withoutUnknownReserve(old).key_figures).toEqual({ ex: 1 });
    // A ply that fails under the temperature alone does have a reserve of 0.
    const strong = takeSnapshot("S", config, config.loadCases[0], [material], { min_rf: 0 });
    expect(withoutUnknownReserve(strong)).toBe(strong);
    const store = createStore();
    localStorage.setItem(SNAPSHOTS_STORAGE_KEY, JSON.stringify([old]));
    store.sub(snapshotsAtom, () => {});
    expect(store.get(snapshotsAtom)[0].key_figures).toEqual({ ex: 1 });
    const project = await importProject(readFileSync(fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/reference.elamx", import.meta.url)), "utf8"));
    const reopened = await importProject(await exportProject({ ...project, snapshots: [old] }));
    expect(reopened.snapshots![0].key_figures).toEqual({ ex: 1 });
  });

  it("keeps whether temperature and moisture stay constant", () => {
    const config = defaultLaminateConfig("l", "L", "cfk");
    const snapshot = takeSnapshot("S", config, { ...config.loadCases[0], deltaT: -100, keepHygrothermalConstant: true }, [material], {});
    expect(snapshotCltRequest(snapshot)).toMatchObject({ loads: { delta_t: -100 }, keep_hygrothermal_constant: true });
  });

  it("takes its columns with it when deleted", () => {
    const store = createStore();
    const snapshot = takeSnapshot("S", defaultLaminateConfig("l", "L", "cfk"), defaultLaminateConfig("l", "L", "cfk").loadCases[0], [material], {});
    store.set(addSnapshotAtom, snapshot);
    store.set(removeSnapshotAtom, snapshot.id);
    expect(store.get(snapshotsAtom)).toEqual([]);
    expect(store.get(comparisonVariantsAtom).some((v) => v.snapshotId)).toBe(false);
  });

  it("travels in the file, and so does its comparison column", async () => {
    const reference = readFileSync(
      fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/reference.elamx", import.meta.url)),
      "utf8",
    );
    const opened = await importProject(reference);
    const laminate = opened.laminates[0];
    const snapshot = takeSnapshot("Vorher", laminate, laminate.loadCases[1], opened.materials, { min_rf: 1.5 }, new Date(0));
    const xml = await exportProject({
      ...opened,
      snapshots: [snapshot],
      comparison: [{ laminateId: laminate.id, loadCaseId: laminate.loadCases[0].id }, snapshotVariant(snapshot.id)],
    });
    const reopened = await importProject(xml);
    expect(reopened.snapshots).toEqual([snapshot]);
    expect(reopened.comparison[1]).toEqual(snapshotVariant(snapshot.id));
    expect(reopened.importNotices).toEqual([]);
    // Computable from the file alone.
    const clt = JSON.parse(await elamx.compute_clt(JSON.stringify(snapshotCltRequest(reopened.snapshots![0]))));
    expect(clt.layer_results.length).toBeGreaterThan(0);
    expect(await exportProject(reopened)).toBe(xml);
  });
});
