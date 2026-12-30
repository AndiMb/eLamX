import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createStore, Provider } from "jotai";
import { createElement, type ComponentType } from "react";
import { prerender } from "react-dom/static";
import { MemoryRouter } from "react-router-dom";
import { exportProject, importProject } from "../../lib/projectFile";
import { MODULE_VIEWS } from "../../modules";
import type { ModuleType } from "../../lib/moduleRegistry";
import { boltedJointDetail, bondedJointDetail, cornerDetail, couponDetail, notchDetail, profileDetail, shearDetail, tubeDetail, type Detail } from "../../store/detailAtoms";
import { cltResponseFamily, layerResultsFamily } from "../../store/derivedAtoms";
import { selectAnalysisAtom } from "../../store/analysisAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, laminateIdsAtom, selectedLoadCaseFamily } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { projectSnapshotAtom, loadProjectAtom } from "../../store/projectAtoms";
import { caseVerdictsFamily } from "../../store/knownReservesAtoms";
import { pressureVesselResponseFamily } from "../../store/pressureVesselAtoms";
import { springInResponseFamily } from "../../store/springInAtoms";
import { cutoutResponseFamily } from "../../store/cutoutAtoms";
import { LoadCasesDialog } from "./LoadCasesDialog";
import { TestEvaluationContent } from "./TestEvaluationContent";

// The example files eLamX itself wrote, opened in the app: what the pages say
// on results of the real core, and what is in the file after saving.

const example = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../../../../elamx-core/core/tests/golden/java/${name}example1.elamx`, import.meta.url)), "utf8");

// The part of a window the pages need; without one jotai forgets what it stores.
vi.hoisted(() => {
  const media = { matches: false, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("window", { localStorage, matchMedia: () => media, addEventListener: () => {}, removeEventListener: () => {} });
});
vi.mock("../../lib/useIsMobile", () => ({ useIsMobile: () => false, useIsNarrow: () => false }));

type Store = ReturnType<typeof createStore>;
beforeEach(() => localStorage.clear());

async function open(xml: string): Promise<{ store: Store; ids: string[] }> {
  const store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(loadProjectAtom, await importProject(xml));
  return { store, ids: store.get(laminateIdsAtom) };
}

async function text(store: Store, component: ComponentType<{ laminateId: string }>, laminateId: string): Promise<string> {
  const { prelude } = await prerender(
    createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(component, { laminateId }))),
  );
  const markup = await new Response(prelude).text();
  return markup.replace(/<style[\s\S]*?<\/style>/g, "").replace(/<[^>]+>/g, " ").replace(/&#x27;/g, "'").replace(/\s+/g, " ");
}

/** Waits for a result and keeps it, as an open page does. */
async function calculated<T>(store: Store, detail: Detail<T>, id: string): Promise<T> {
  return new Promise((resolve, reject) => {
    const look = () => {
      const state = store.get(detail.result(id));
      if (state.state === "hasError") reject(state.error);
      if (state.state === "hasData" && state.data !== null) resolve(state.data);
    };
    store.sub(detail.result(id), look);
    store.sub(detail.stale(id), () => {});
    look();
  });
}

async function page(store: Store, kind: ModuleType, id: string) {
  const view = MODULE_VIEWS[kind];
  if (view.scope !== "laminate") throw new Error(kind);
  return { line: await text(store, view.Summary!, id), page: await text(store, view.Content!, id) };
}

/** What has to survive a save: everything but what is made anew. */
async function survives(store: Store, xml: string) {
  const saved = await exportProject(store.get(projectSnapshotAtom));
  const [first, again] = [await importProject(xml), await importProject(saved)];
  const kept = ({ laminates }: typeof first) => laminates.map((l) => ({ ...l, loadCases: l.loadCases?.map((c) => ({ ...c, id: "" })) }));
  expect(kept(again)).toEqual(kept(first));
  expect(again.materials).toEqual(first.materials);
  expect(again.analyses ?? {}).toEqual(first.analyses ?? {});
  return saved;
}

describe("the pages of the details, on eLamX's example files", () => {
  it("show a bolted joint", async () => {
    const xml = example("boltedjoint");
    const { store, ids } = await open(xml);
    const id = ids.find((i) => store.get(laminateConfigFamily(i)).analyses?.boltedJoint?.length)!;
    const result = await calculated(store, boltedJointDetail, id);
    const shown = await page(store, "boltedJoint", id);
    expect(result.critical).not.toBeNull();
    expect(shown.line).toMatch(/Bolzenverbindung: (alle Nachweise erfüllt|versagt)|Bolted joint: (all checks fulfilled|fails)/);
    expect(shown.page).toMatch(/Nettozug|Net tension/);
    // Only this laminate and the bolt are checked.
    expect(shown.page).toMatch(/das zweite Teil nicht|not the second part/);
    await survives(store, xml);
  });

  it("show a bonded joint", async () => {
    const xml = example("bondedjoint");
    const { store, ids } = await open(xml);
    const id = ids.find((i) => store.get(laminateConfigFamily(i)).analyses?.bondedJoint?.length)!;
    const entries = store.get(laminateConfigFamily(id)).analyses!.bondedJoint;
    for (let index = 0; index < entries.length; index++) {
      store.set(selectAnalysisAtom, { kind: "bondedJoint", ownerId: id, index });
      await calculated(store, bondedJointDetail, id);
      expect((await page(store, "bondedJoint", id)).page).toMatch(/Schubspannung|Shear stress/);
    }
    await survives(store, xml);
  });

  it("show a profile", async () => {
    const xml = example("profile");
    const { store, ids } = await open(xml);
    const id = ids.find((i) => store.get(laminateConfigFamily(i)).analyses?.profile?.length)!;
    const result = await calculated(store, profileDetail, id);
    const shown = await page(store, "profile", id);
    expect(result.walls.length).toBeGreaterThan(1);
    expect(shown.page).toMatch(/Knicklast|buckling load/i);
    expect(shown.line).toMatch(/Profil/);
    await survives(store, xml);
  });

  it("show the strength of a plate with a hole", async () => {
    const xml = example("notch");
    const { store, ids } = await open(xml);
    const id = ids[0];
    await store.get(cutoutResponseFamily(id));
    const result = await calculated(store, notchDetail, id);
    expect((await page(store, "cutout", id)).page).toContain("σ N");
    expect(result.kt).toBeGreaterThan(1);
    await survives(store, xml);
  });

  it("show a tube in place of the vessel", async () => {
    const xml = example("tube");
    const { store, ids } = await open(xml);
    const id = ids[0];
    await store.get(cltResponseFamily(id));
    await store.get(pressureVesselResponseFamily(id));
    const result = await calculated(store, tubeDetail, id);
    const shown = await page(store, "pressureVessel", id);
    expect(result.shares.length).toBeGreaterThan(0);
    expect(shown.page).toMatch(/γ/);
    expect(shown.line).toMatch(/Rohr|Tube/);
    // What only holds for the pressure is not shown beside it.
    expect(shown.page).not.toMatch(/Verlängerung|ΔL/);
    await survives(store, xml);
  });

  it("show two criteria with load levels, the shear and all load cases", async () => {
    const xml = example("strength");
    const { store, ids } = await open(xml);
    const id = ids.find((i) => store.get(laminateConfigFamily(i)).layers.some((l) => l.extraCriteria))!;
    const config = store.get(laminateConfigFamily(id));
    expect(config.layers.some((l) => l.criterionLevel !== undefined || l.extraLevels)).toBe(true);
    const all = caseVerdictsFamily(id);
    store.sub(all, () => {});
    await vi.waitFor(() => expect(store.get(all).every((c) => c.verdict)).toBe(true));
    expect(store.get(all).length).toBeGreaterThan(1);
    expect(await text(store, (p) => createElement(LoadCasesDialog, { ...p, onClose: () => {} }), id)).toMatch(/Kleinster Reservefaktor aller|Smallest reserve factor of all/);

    const loaded = config.loadCases!.find((c) => c.transverse)!;
    store.set(selectedLoadCaseFamily(id), loaded.id);
    expect(store.get(activeLoadCaseFamily(id)).id).toBe(loaded.id);
    store.sub(layerResultsFamily(id), () => {});
    await vi.waitFor(() => expect(store.get(layerResultsFamily(id))).not.toBeNull());
    const shear = await calculated(store, shearDetail, id);
    expect(shear.plies.length).toBeGreaterThan(0);
    const shown = await page(store, "clt", id);
    // The head answers for the plies and for the shear between them.
    expect(shown.line).toMatch(/interlaminar/i);
    expect(shown.page).toContain("k 1");
    const saved = await survives(store, xml);
    expect(saved).toMatch(/criterion2|<level/);
  });

  it("show a corner bent open", async () => {
    const { store, ids } = await open(example("tube"));
    const id = ids[0];
    const { springInInputFamily } = await import("../../store/springInAtoms");
    store.set(springInInputFamily(id), (input) => ({ ...input, radius: 8, opening_moment: 50 }));
    await store.get(springInResponseFamily(id)).catch(() => {});
    const result = await calculated(store, cornerDetail, id);
    expect(result.maximum).toBeGreaterThan(0);
    expect((await page(store, "springIn", id)).page).toMatch(/Größte Zugspannung|Largest tension/);
    const saved = await exportProject(store.get(projectSnapshotAtom));
    expect(Object.values((await importProject(saved)).laminates).length).toBeGreaterThan(0);
    const again = await open(saved);
    expect(again.store.get(springInInputFamily(id)).opening_moment).toBe(50);
  });

  it("show the evaluation of tests", async () => {
    const xml = example("coupon");
    const { store } = await open(xml);
    const result = await calculated(store, couponDetail, "");
    const shown = await text(store, TestEvaluationContent, "");
    expect(result.b_basis).toBeGreaterThan(0);
    expect(shown).toMatch(/B-Wert|B-basis/);
    await survives(store, xml);
  });
});
