import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { translate } from "../i18n";
import { defaultMaterial, type LayerRow } from "../lib/constants";
import { buildReport } from "../lib/report/build";
import { collectResults } from "../lib/report/collect";
import { defaultFormats } from "../lib/report/context";
import { defaultReportTemplate } from "../lib/report/model";
import { reserveOf } from "../lib/strengthVerdict";
import { elamx } from "../lib/wasm";
import { MODULE_VIEWS, type LaminateModule } from "../modules";
import { addAnalysisAtom } from "../store/analysisAtoms";
import { cltStaleFamily } from "../store/derivedAtoms";
import { deformationInputFamily, deformationSummaryFamily } from "../store/deformationAtoms";
import { knownReservesFamily, plyMiddleFamily, strengthVerdictFamily } from "../store/knownReservesAtoms";
import { addLaminateAtom, laminateConfigFamily, laminateIdsAtom, type LoadCase } from "../store/laminateAtoms";
import { envelopeChoiceFamily, laminateEnvelopeRayKey, loadableLaminateEnvelopeRayFamily } from "../store/laminateEnvelopeAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { projectSnapshotAtom } from "../store/projectAtoms";
import { LaminateFailureSummary } from "./LaminateFailureSummary";
import { LayerDetailPanel } from "./LayerDetailPanel";
import { LayerResultsPanel } from "./LayerResultsPanel";

// What a result leaves out is said beside it - and only where it leaves
// something out.

vi.hoisted(() => {
  const media = { matches: false, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("window", { localStorage, matchMedia: () => media, addEventListener: () => {}, removeEventListener: () => {} });
});

let store: ReturnType<typeof createStore>;
beforeEach(() => {
  localStorage.clear();
  store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [
    { ...defaultMaterial(), id: "m", name: "CFK", r_par_ten: 2000, r_par_com: 1200, r_nor_com: 300, r_shear: 30, r_nor_ten: 60 },
  ]);
});

function laminate(layers: Partial<LayerRow>[], loadCase: Partial<LoadCase>): string {
  store.set(laminateIdsAtom, []);
  const id = store.set(addLaminateAtom, "m");
  store.set(laminateConfigFamily(id), (c) => ({
    ...c,
    symmetric: false,
    layers: layers.map((layer, i) => ({ ...c.layers[0], id: `l${i}`, angle: 0, thickness: 1, criterionId: "max_stress" as const, ...layer })),
    loadCases: [{ ...c.loadCases[0], ...loadCase }],
  }));
  return id;
}

async function solved(id: string) {
  for (const atom of [strengthVerdictFamily(id), knownReservesFamily(id), cltStaleFamily(id)]) store.sub(atom, () => {});
  await vi.waitFor(() => {
    expect(store.get(cltStaleFamily(id))).toBe(false);
    expect(store.get(strengthVerdictFamily(id))).not.toBeNull();
  });
  return store.get(strengthVerdictFamily(id))!;
}

const plain = (markup: string) => markup.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
const render = (element: Parameters<typeof renderToStaticMarkup>[0]) =>
  plain(renderToStaticMarkup(createElement(Provider, { store }, createElement(MemoryRouter, null, element))));

async function page(id: string, moduleId: keyof typeof MODULE_VIEWS): Promise<string> {
  const Content = (MODULE_VIEWS[moduleId] as LaminateModule).Content!;
  await vi.waitFor(() => expect(render(createElement(Content, { laminateId: id } as never))).not.toContain(translate("de", "offline.loadingPage" as never)), 20_000);
  return render(createElement(Content, { laminateId: id } as never));
}

async function report(sections: string[]): Promise<string> {
  const template = { ...defaultReportTemplate(), sections, laminates: [], loadCases: "all" as const, detail: "results" as const };
  const collected = await collectResults(template as never, store.get(projectSnapshotAtom), elamx, () => "");
  const ctx = { t: (k: never, p: never) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf", detail: "results" };
  const doc = buildReport(template as never, collected, ctx as never, { projectName: "", author: "", date: new Date(0), version: "" });
  return JSON.stringify(doc.sections.flatMap((s) => s.blocks).filter((b) => b.t === "paragraph" || b.t === "figure"));
}

/** Shear, and bending across the fibre - see samePlace.test.ts. */
const BENT = { dofValues: [-10, 0, 32, 0, 0.7, -0.7] };
const PULLED = { dofValues: [100, 0, 0, 0, 0, 0] };
const LEVELS = /Lastniveaus .*nicht berücksichtigt/;
const SHEAR = /Querkräfte des Lastfalls .*nicht berücksichtigt/;

describe("the middle of a ply", () => {
  const WORST = /Mitte von Lage 1 am ungünstigsten: RF = 0,93[78]/;

  it("is named with its value where it is the worst and was not asked for", async () => {
    const id = laminate([{ criterionId: "hashin" }], BENT);
    expect(reserveOf(await solved(id))).toBeCloseTo(30 / 32, 9);
    expect(render(createElement(LayerResultsPanel, { laminateId: id }))).toMatch(WORST);
    expect(await report(["layerResults"])).toMatch(WORST);
    store.set(plyMiddleFamily(id), true);
    expect(render(createElement(LayerResultsPanel, { laminateId: id }))).not.toMatch(WORST);
  });

  it("is named too where the shear between the plies is worse still", async () => {
    const id = laminate([{ criterionId: "hashin" }], { ...BENT, transverse: { q_x: 1000, q_y: 0 } });
    store.set(materialsAtom, (all) => all.map((m) => ({ ...m, additional_values: { ...m.additional_values, "interlaminar.r13": 60, "interlaminar.r23": 40 } })));
    expect(await solved(id)).toMatchObject({ place: "shear" });
    expect(render(createElement(LayerResultsPanel, { laminateId: id }))).toMatch(WORST);
  });

  // The same stress over the whole ply: the three places differ by rounding.
  it("is not the worst by rounding alone", async () => {
    for (const angle of [10, 20, 30, 45, 60, 75]) {
      const id = laminate([0, angle, -angle, 90, -angle, angle, 0].map((a) => ({ angle: a, thickness: 0.13 })), { dofValues: [313.7, 41.3, 17.9, 0, 0, 0] });
      expect(await solved(id), String(angle)).not.toMatchObject({ place: "middle" });
      expect(render(createElement(LayerResultsPanel, { laminateId: id }))).not.toContain("am ungünstigsten");
    }
  });
});

describe("calculations without load levels and shear", () => {
  const all = { ...PULLED, transverse: { q_x: 10, q_y: 0 } };

  // First ply failure counts the load levels, as eLamX does.
  it.each([
    ["lastPlyFailure", null, true],
    ["laminateFailure", "final", true],
    ["laminateFailure", "first_ply", false],
  ] as const)("say so, and only then: %s %s", async (moduleId, kind, ignored) => {
    const choose = (id: string) => kind && store.set(envelopeChoiceFamily(id), (c) => ({ ...c, kind }));
    const simple = laminate([{}, { angle: 90 }], PULLED);
    await solved(simple);
    choose(simple);
    expect(await page(simple, moduleId)).not.toMatch(/nicht berücksichtigt/);
    // The level of the second criterion counts as well.
    for (const layer of [{ criterionLevel: 0.667 }, { extraCriteria: ["hashin" as const], extraLevels: [0.667] }]) {
      const id = laminate([layer, { angle: 90 }], all);
      await solved(id);
      choose(id);
      if (kind) {
        store.sub(loadableLaminateEnvelopeRayFamily(laminateEnvelopeRayKey(id, kind)), () => {});
        const summary = () => render(createElement(LaminateFailureSummary, { laminateId: id }));
        await vi.waitFor(() => expect(summary()).toMatch(SHEAR));
        expect(LEVELS.test(summary())).toBe(ignored);
      }
      expect(LEVELS.test(await page(id, moduleId))).toBe(ignored);
      expect(await page(id, moduleId)).toMatch(SHEAR);
    }
  });

  it("the deflection of a plate names the shear", async () => {
    const simple = laminate([{ criterionLevel: 0.667 }], PULLED);
    const bent = async (id: string) => {
      store.set(deformationInputFamily(id), (c) => ({ ...c, loads: [{ kind: "Surface", name: "q", force: 1e-6 }] }) as typeof c);
      store.sub(deformationSummaryFamily(id), () => {});
      await vi.waitFor(() => expect(store.get(deformationSummaryFamily(id))).not.toBeNull());
      return page(id, "deformation");
    };
    expect(await bent(simple)).not.toMatch(/nicht berücksichtigt/);
    const id = laminate([{}], all);
    expect(await bent(id)).toMatch(SHEAR);
    store.set(addAnalysisAtom, { kind: "deformation", ownerId: id, label: "w" });
    store.set(deformationInputFamily(id), (c) => ({ ...c, loads: [{ kind: "Surface", name: "q", force: 1e-6 }] }) as typeof c);
    expect(await report(["deformation"])).toMatch(SHEAR);
  });

  it("in the report too", async () => {
    const id = laminate([{ criterionLevel: 0.667 }, { angle: 90 }], all);
    store.set(addAnalysisAtom, { kind: "lastPlyFailure", ownerId: id, label: "LPF" });
    const text = await report(["failureSequence"]);
    expect(text).toMatch(LEVELS);
    expect(text).toMatch(SHEAR);
  });
});

describe("the stresses of a ply in its failure body", () => {
  const FIRST = /nur das erste Kriterium/;
  const detail = async (layer: Partial<LayerRow>, loadCase = PULLED) => {
    const id = laminate([layer], loadCase);
    await solved(id);
    return render(createElement(LayerDetailPanel, { laminateId: id, index: 0, onClose: () => {} }));
  };

  it("say that the body has one criterion at full load", async () => {
    expect(await detail({})).not.toMatch(FIRST);
    expect(await detail({ criterionLevel: 0.667 })).toMatch(FIRST);
    expect(await detail({ extraCriteria: ["hashin"] })).toMatch(FIRST);
  });

  it("have a row for the middle where it governs", async () => {
    expect(await detail({ criterionId: "hashin" }, BENT)).toMatch(/oben .*Mitte .*unten/)
  });
});
