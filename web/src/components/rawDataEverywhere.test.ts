import { createElement, type ComponentType } from "react";
import { prerender } from "react-dom/static";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { translate } from "../i18n";
import { defaultMaterial } from "../lib/constants";
import type { RawData } from "../lib/generated/RawData";
import { MODULE_LIST, type ModuleType } from "../lib/moduleRegistry";
import { rawChoice } from "../lib/rawChoice";
import { elamx, lastCall } from "../lib/wasm";
import { MODULE_VIEWS } from "../modules";
import type { RawSource } from "../modules/types";
import { bucklingInputFamily } from "../store/bucklingAtoms";
import { cutoutInputFamily } from "../store/cutoutAtoms";
import { boltedJointInputFamily, bondedJointInputFamily, profileInputFamily } from "../store/detailAtoms";
import { deformationInputFamily } from "../store/deformationAtoms";
import { addLaminateAtom, defaultLoadCase, laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { pressureVesselInputFamily } from "../store/pressureVesselAtoms";
import { springInInputFamily } from "../store/springInAtoms";

// Whenever a page has a result, its raw data exist: for every calculation of
// a laminate, also where the laminate allows only one of the two that a page
// makes.

vi.hoisted(() => {
  const media = { matches: false, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("window", { localStorage, matchMedia: () => media, addEventListener: () => {}, removeEventListener: () => {} });
});
vi.mock("../lib/useIsMobile", () => ({ useIsMobile: () => false, useIsNarrow: () => false }));

type Store = ReturnType<typeof createStore>;
beforeEach(() => localStorage.clear());

const STRENGTHS = { "interlaminar.r13": 80, "interlaminar.r23": 50, "interlaminar.r33t": 40 };

function project(angles: number[], symmetric: boolean): { store: Store; id: string } {
  const store = createStore();
  store.sub(materialsAtom, () => {});
  const material = defaultMaterial();
  store.set(materialsAtom, [{ ...material, id: "m", additional_values: { ...material.additional_values, ...STRENGTHS } }]);
  const id = store.set(addLaminateAtom, "m");
  store.set(laminateConfigFamily(id), (c) => ({
    ...c,
    symmetric,
    layers: angles.map((angle, i) => ({ ...c.layers[0], id: `l${i}`, angle, thickness: 0.25, criterionId: "puck" as const })),
    loadCases: [{ ...defaultLoadCase("LF"), dofValues: [100, 0, 0, 0, 0, 0] }],
  }));
  return { store, id };
}

async function text(store: Store, Page: ComponentType<{ laminateId: string }>, id: string): Promise<string> {
  const { prelude } = await prerender(
    createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(Page, { laminateId: id }))),
  );
  return (await new Response(prelude).text()).replace(/<style[\s\S]*?<\/style>/g, "").replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
}

/** The raw data the panel opens with, or null where it would say that there
 *  is no result yet. */
async function rawOf(store: Store, kind: ModuleType, id: string): Promise<RawData | null> {
  const page: RawSource = MODULE_VIEWS[kind].raw ?? { entry: "compute_clt" };
  if ("ask" in page) {
    const ask = page.ask(store.get, id);
    return ask && (JSON.parse(await ask()) as RawData);
  }
  const slot = page.slot?.(store.get, id) ?? id;
  const slotOf = (entry: string) => (entry === page.entry ? slot : id);
  const also = page.also?.filter((a) => a.active(store.get, id)) ?? [];
  const entry = rawChoice(page.entry, also, null, (e) => lastCall(e, slotOf(e)) !== null);
  const call = lastCall(entry, slotOf(entry));
  return call && (JSON.parse(await elamx.compute_raw(entry, String(call.args[0]))) as RawData);
}

const VARIANTS: { name: string; kind?: ModuleType; method?: string; set?: (store: Store, id: string) => void }[] = [
  { name: "as it is" },
  { name: "with a loaded plate", kind: "buckling", set: (s, id) => s.set(bucklingInputFamily(id), (i) => ({ ...i, n_x: -10 })) },
  {
    name: "with a loaded plate",
    kind: "deformation",
    set: (s, id) => s.set(deformationInputFamily(id), (i) => ({ ...i, loads: [{ kind: "Surface" as const, name: "p", force: 0.01 }] })),
  },
  { name: "with a load", kind: "boltedJoint", set: (s, id) => s.set(boltedJointInputFamily(id), (i) => ({ ...i, load: 1000 })) },
  { name: "with a load", kind: "bondedJoint", set: (s, id) => s.set(bondedJointInputFamily(id), (i) => ({ ...i, load: 100, adhesive_e: 3000, adhesive_g: 1000 })) },
  { name: "with a load", kind: "profile", set: (s, id) => s.set(profileInputFamily(id), (i) => ({ ...i, force_n: -1000 })) },
  { name: "with a notched strength", kind: "cutout", method: "compute_notch", set: (s, id) => s.set(cutoutInputFamily(id), (i) => ({ ...i, n_x: 100, notch: { strength0: 500, method: "asc" as const, distance: null, width: 50 } })) },
  { name: "with a load", kind: "cutout", set: (s, id) => s.set(cutoutInputFamily(id), (i) => ({ ...i, n_x: 100 })) },
  { name: "with a pressure", kind: "pressureVessel", set: (s, id) => s.set(pressureVesselInputFamily(id), (i) => ({ ...i, pressure: 1, radius: 100 })) },
  { name: "as a tube", kind: "pressureVessel", method: "compute_tube", set: (s, id) => s.set(pressureVesselInputFamily(id), (i) => ({ ...i, pressure: 1, radius: 100, torque: 1000 })) },
  { name: "bent open", kind: "springIn", method: "compute_corner_unfolding", set: (s, id) => s.set(springInInputFamily(id), (i) => ({ ...i, radius: 8, opening_moment: 5 })) },
];

const LAMINATES = { symmetric: [[0, 45, -45, 90], true], unsymmetric: [[0, 45, 90, 30], false] } as const;
const kinds = MODULE_LIST.filter((m) => m.scope === "laminate" && MODULE_VIEWS[m.id].Content !== null).map((m) => m.id);
const cases = kinds.flatMap((kind) =>
  VARIANTS.filter((v) => !v.kind || v.kind === kind).flatMap((variant) =>
    (Object.keys(LAMINATES) as (keyof typeof LAMINATES)[]).map((laminate) => ({ kind, variant, laminate, name: variant.name })),
  ),
);

/** How often the page of a kind had a result, over all its cases. */
const results: Partial<Record<ModuleType, number>> = {};

describe("where a page shows a result there are raw data", () => {
  it.each(cases)("$kind, $laminate, $name", { timeout: 30_000 }, async ({ kind, variant, laminate }) => {
    const [angles, symmetric] = LAMINATES[laminate];
    const { store, id } = project([...angles], symmetric);
    variant.set?.(store, id);
    const view = MODULE_VIEWS[kind];
    if (view.scope !== "laminate") throw new Error(kind);
    // Without a line of its own a page is judged by the plies' result.
    const Head = view.Summary ?? (MODULE_VIEWS.clt as typeof view).Summary!;
    let line = "";
    await vi.waitFor(
      async () => {
        await text(store, view.Content!, id);
        const before = line;
        line = await text(store, Head, id);
        expect(line.trim()).not.toBe("");
        expect(line).toBe(before);
      },
      { timeout: 25_000, interval: 60 },
    );
    // Nothing can be calculated, or nothing is asked yet.
    if (line.includes(translate("de", "results.none")) || /eingeben/.test(line)) return;
    results[kind] = (results[kind] ?? 0) + 1;
    const raw = await rawOf(store, kind, id);
    expect(raw, line).not.toBeNull();
    expect(raw!.quantities.length).toBeGreaterThan(0);
    // They open on what the result line is from.
    if (variant.method) expect(raw!.method).toBe(variant.method);
  });

  it("was asked of every kind", () => {
    expect(kinds.filter((kind) => !results[kind])).toEqual([]);
  });
});

describe("the calculation the raw data are about", () => {
  const corner = { entry: "compute_corner_unfolding" as const, label: "rawData.corner" as const, active: () => true, first: true };
  const has = (...entries: string[]) => (entry: string) => entries.includes(entry);
  it("is the one the result of the page is from, else one that has a result", () => {
    expect(rawChoice("compute_spring_in", [corner], null, has("compute_spring_in", "compute_corner_unfolding"))).toBe("compute_corner_unfolding");
    expect(rawChoice("compute_spring_in", [corner], null, has("compute_spring_in"))).toBe("compute_spring_in");
    expect(rawChoice("compute_spring_in", [{ ...corner, first: false }], null, has("compute_corner_unfolding"))).toBe("compute_corner_unfolding");
    // Chosen by hand it stays, also without a result.
    expect(rawChoice("compute_spring_in", [corner], "compute_spring_in", has("compute_corner_unfolding"))).toBe("compute_spring_in");
  });
});
