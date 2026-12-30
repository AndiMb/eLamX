import { beforeEach, describe, expect, it } from "vitest";
import { createStore, Provider, type Atom } from "jotai";
import { createElement, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router-dom";
import { defaultMaterial } from "../lib/constants";
import type { Loadable } from "../lib/loadable";
import type { MaterialDto } from "../lib/types";
import { cltStaleFamily, layerResultsFamily } from "../store/derivedAtoms";
import { defaultLaminateConfig, defaultLoadCase, laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { cutoutInputFamily, cutoutStaleFamily } from "../store/cutoutAtoms";
import { deformationInputFamily, deformationStaleFamily } from "../store/deformationAtoms";
import { deckStaleFamily, solverSettingsAtom } from "../store/exportAtoms";
import { envelopeChoiceFamily, laminateEnvelopeRayKey, loadableLaminateEnvelopeRayFamily } from "../store/laminateEnvelopeAtoms";
import { lastPlyFailureInputFamily, lastPlyFailureStaleFamily } from "../store/lastPlyFailureAtoms";
import { pressureVesselInputFamily, pressureVesselStaleFamily } from "../store/pressureVesselAtoms";
import { springInInputFamily, springInStaleFamily } from "../store/springInAtoms";
import { vibrationStaleFamily } from "../store/vibrationAtoms";
import { MODULE_VIEWS, type LaminateModule } from "../modules";
import { de } from "../i18n/de";
import { en } from "../i18n/en";
import { de as offline } from "../i18n/parts/offline";
import * as strength from "../i18n/parts/strength";
import { LayerResultsPanel } from "./LayerResultsPanel";
import { ThroughThicknessSheet } from "./ThroughThicknessSheet";
import { ReserveFactorChart } from "./charts/ReserveFactorChart";
import { hoverZFamily } from "../store/uiAtoms";
import { loadablePlateFieldFamily, plateViewFamily } from "../store/plateViewAtoms";

// The pages and result lines as they are rendered, on results of the real
// core: what a reader is told, not what an atom holds.

let id = 0;
let ID = "";
beforeEach(() => {
  localStorage.clear();
  ID = `page-${++id}`;
});

type Store = ReturnType<typeof createStore>;

function laminate(material: Partial<MaterialDto> = {}, angles = [0, 90]): Store {
  const store = createStore();
  // Mounted first: without a window its storage is empty, and mounting reads it.
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK", ...material }]);
  store.set(laminateConfigFamily(ID), {
    ...defaultLaminateConfig(ID, "L", ""),
    loadCases: [{ ...defaultLoadCase("1"), dofValues: [1000, 0, 0, 0, 0, 0] }],
    symmetric: true,
    layers: angles.map((angle, i) => ({
      id: `l${i}`,
      name: "",
      angle,
      thickness: 0.25,
      materialId: "m",
      criterionId: "max_stress" as const,
    })),
  });
  return store;
}

/** Waits until a calculation belongs to the current input. */
async function settled(store: Store, state: Atom<boolean> | Atom<Loadable<unknown>>): Promise<void> {
  const done = () => {
    const value = store.get(state as Atom<boolean | Loadable<unknown>>);
    return typeof value === "boolean" ? !value : value.state === "hasError" || (value.state === "hasData" && !value.stale);
  };
  await new Promise<void>((resolve) => {
    const stop = store.sub(state as Atom<unknown>, () => done() && resolve());
    if (done()) resolve();
    void stop;
  });
}

/** A page that is still being fetched is asked again when it is there. */
async function html(store: Store, Page: ComponentType<{ laminateId: string }>): Promise<string> {
  for (;;) {
    const page = renderToStaticMarkup(
      createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(Page, { laminateId: ID }))),
    );
    if (!page.includes(offline["offline.loadingPage"])) return page;
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}

describe("the ply table", () => {
  it("does not show a missing strength as a failed ply", async () => {
    const store = laminate({ r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 });
    store.sub(layerResultsFamily(ID), () => {});
    await settled(store, cltStaleFamily(ID));
    const page = await html(store, LayerResultsPanel);
    expect(page).not.toContain("0,000");
    expect(page).not.toMatch(/class="[^"]*\b(failed|failing|critical)\b/);
    expect(page).toContain("nicht bestimmbar");
    expect(page).toContain("Festigkeitswerte fehlen bei CFK");
  });

  it("still shows a ply that fails", async () => {
    const store = laminate({ r_par_ten: 1 });
    store.sub(layerResultsFamily(ID), () => {});
    await settled(store, cltStaleFamily(ID));
    const page = await html(store, LayerResultsPanel);
    expect(page).toMatch(/class="[^"]*\bfailing\b/);
    expect(page).not.toContain("nicht bestimmbar");
  });
});

describe("the charts of the reserve", () => {
  const solved = async (material: Partial<MaterialDto>) => {
    const store = laminate(material);
    store.sub(layerResultsFamily(ID), () => {});
    await settled(store, cltStaleFamily(ID));
    return store;
  };
  it("mark no ply in the sheet without strengths", async () => {
    const store = await solved(NO_STRENGTHS);
    store.set(hoverZFamily(ID), 0.1);
    const page = await html(store, ThroughThicknessSheet);
    expect(page).not.toContain("var(--danger)");
    expect(page).not.toContain("tt-critical");
    expect(page).not.toContain("tt-metric-line");
    expect(page).not.toContain("NaN");
    expect(page).toContain("Festigkeitswerte fehlen bei CFK");
    expect(page).toMatch(/oben ?=.*nicht bestimmbar/);
  });
  it("draw no bar without strengths", async () => {
    const page = await html(await solved(NO_STRENGTHS), ReserveFactorChart);
    expect(page).not.toContain("<rect");
    expect(page).toContain("Festigkeitswerte fehlen bei CFK");
  });
  it("still draw a ply that fails", async () => {
    const store = await solved({ r_par_ten: 1 });
    expect(await html(store, ThroughThicknessSheet)).toContain("tt-critical");
    expect(await html(store, ReserveFactorChart)).toContain("<rect");
  });
});

const NO_STRENGTHS = { r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 };
const STRENGTHS = { r_par_ten: 2000, r_par_com: 1200, r_nor_ten: 60, r_nor_com: 200, r_shear: 90 };

/** The result line and the page of a module, once it has its result. */
async function rendered(store: Store, moduleId: keyof typeof MODULE_VIEWS, stale: Atom<boolean>) {
  const module = MODULE_VIEWS[moduleId] as LaminateModule;
  store.sub(layerResultsFamily(ID), () => {});
  await settled(store, cltStaleFamily(ID));
  await settled(store, stale);
  return {
    line: await html(store, module.Summary as ComponentType<{ laminateId: string }>),
    page: await html(store, module.Content as ComponentType<{ laminateId: string }>),
  };
}
const HOLDS = /result-verdict holds/;

describe("deformation", () => {
  it("compares with a limit only where there is one", async () => {
    const store = laminate();
    store.set(deformationInputFamily(ID), (c) => ({ ...c, loads: [{ kind: "Surface", name: "q", force: 1e-6 }] }) as typeof c);
    const free = await rendered(store, "deformation", deformationStaleFamily(ID));
    expect(free.line).not.toMatch(HOLDS);
    store.set(deformationInputFamily(ID), (c) => ({ ...c, max_displacement_z: 5 }));
    expect((await rendered(store, "deformation", deformationStaleFamily(ID))).line).toMatch(HOLDS);
  });
  it("paints no reserve on the plate without strengths", async () => {
    const store = laminate(NO_STRENGTHS);
    store.set(deformationInputFamily(ID), (c) => ({ ...c, loads: [{ kind: "Surface", name: "q", force: 1e-3 }] }) as typeof c);
    store.set(plateViewFamily(ID), (c) => ({ ...c, field: "ReserveFactor" as const }));
    store.sub(loadablePlateFieldFamily(ID), () => {});
    await settled(store, loadablePlateFieldFamily(ID));
    const { page } = await rendered(store, "deformation", deformationStaleFamily(ID));
    expect(page).toContain("Festigkeitswerte fehlen bei CFK");
    expect(page).not.toContain("plate3d-legend");
  });
  it("has no verdict without a load", async () => {
    const store = laminate();
    store.set(deformationInputFamily(ID), (c) => ({ ...c, loads: [], max_displacement_z: 5 }));
    expect((await rendered(store, "deformation", deformationStaleFamily(ID))).line).not.toMatch(HOLDS);
  });
});

describe("the size of a cutout", () => {
  // As eLamX names it and writes it to the file: the full size, never from the
  // centre outwards. The edge stresses do not depend on it, so a wrong word
  // would show nowhere here - but eLamX reads the hole from the same number.
  it.each([
    [{ shape: "circular", a: 8 }, ["Durchmesser a"]],
    [{ shape: "elliptical", a: 8, b: 4 }, ["Länge a in x-Richtung", "Länge b in y-Richtung"]],
    [{ shape: "square", a: 8, terms: 11 }, ["Länge a"]],
    [{ shape: "rectangular", a: 8, b: 4, terms: 11 }, ["Länge a", "Tiefe b"]],
  ] as const)("is asked for as eLamX does: %j", async (geometry, labels) => {
    const store = laminate();
    store.set(cutoutInputFamily(ID), (c) => ({ ...c, geometry }));
    const { page } = await rendered(store, "cutout", cutoutStaleFamily(ID));
    for (const label of labels) expect(page).toContain(label);
    expect(page).toMatch(/value="8(,0+)?"/);
  });
  it("is nowhere called a radius or a half length", () => {
    for (const texts of [de, en, strength.de, strength.en]) {
      for (const [key, text] of Object.entries(texts)) {
        if (/^(strength\.)?cutout\./.test(key)) expect(text, key).not.toMatch(/radius|halbachse|semi-ax|halbe[n]? (seite|kante)|half side/i);
      }
    }
  });
});

describe("vibration", () => {
  it("names the lowest frequency and judges nothing", async () => {
    const { line, page } = await rendered(laminate({ rho: 1.6e-9 }), "vibration", vibrationStaleFamily(ID));
    expect(line).toContain("Hz");
    expect(line).not.toMatch(HOLDS);
    expect(page).toContain("Eigenfrequenzen");
  });
});

describe("last ply failure", () => {
  it("shows no load factors without strengths", async () => {
    const store = laminate(NO_STRENGTHS);
    store.set(lastPlyFailureInputFamily(ID), (c) => ({ ...c, loads: { ...c.loads, n_x: 100 } }));
    const { line, page } = await rendered(store, "lastPlyFailure", lastPlyFailureStaleFamily(ID));
    expect(line).toContain("CFK");
    expect(line).not.toMatch(HOLDS);
    expect(page).toContain("Festigkeitswerte fehlen bei CFK");
    expect(page).not.toContain("Lastfaktoren");
  });
  it("holds under a small load and not without one", async () => {
    const store = laminate(STRENGTHS);
    store.set(lastPlyFailureInputFamily(ID), (c) => ({ ...c, loads: { ...c.loads, n_x: 1 } }));
    expect((await rendered(store, "lastPlyFailure", lastPlyFailureStaleFamily(ID))).line).toMatch(HOLDS);
    store.set(lastPlyFailureInputFamily(ID), (c) => ({ ...c, loads: { ...c.loads, n_x: 0 } }));
    expect((await rendered(store, "lastPlyFailure", lastPlyFailureStaleFamily(ID))).line).not.toMatch(HOLDS);
  });
});

describe("failure body", () => {
  it("shows no surface without strengths", async () => {
    const store = laminate(NO_STRENGTHS);
    store.sub(layerResultsFamily(ID), () => {});
    await settled(store, cltStaleFamily(ID));
    await settled(
      store,
      loadableLaminateEnvelopeRayFamily(laminateEnvelopeRayKey(ID, store.get(envelopeChoiceFamily(ID)).kind)) as Atom<Loadable<unknown>>,
    );
    const module = MODULE_VIEWS.laminateFailure as LaminateModule;
    expect(await html(store, module.Summary as ComponentType<{ laminateId: string }>)).not.toMatch(HOLDS);
    const page = await html(store, module.Content as ComponentType<{ laminateId: string }>);
    expect(page).toContain("CFK");
    expect(page).not.toContain("<canvas");
    expect(page).not.toContain("Schnittpunkte");
  });
});

describe("cutout", () => {
  it("names the peak at the edge, and none without a load", async () => {
    const store = laminate();
    const loaded = await rendered(store, "cutout", cutoutStaleFamily(ID));
    expect(loaded.line).toContain("N/mm");
    expect(loaded.line).not.toMatch(HOLDS);
    store.set(cutoutInputFamily(ID), (c) => ({ ...c, n_x: 0, n_y: 0, n_xy: 0, m_x: 0, m_y: 0, m_xy: 0 }));
    expect((await rendered(store, "cutout", cutoutStaleFamily(ID))).line).not.toContain("N/mm");
  });
});

describe("pressure vessel", () => {
  it("judges with strengths and pressure only", async () => {
    const store = laminate(STRENGTHS);
    store.set(pressureVesselInputFamily(ID), (c) => ({ ...c, pressure: 0.01 }));
    expect((await rendered(store, "pressureVessel", pressureVesselStaleFamily(ID))).line).toMatch(HOLDS);
    store.set(pressureVesselInputFamily(ID), (c) => ({ ...c, pressure: 0 }));
    expect((await rendered(store, "pressureVessel", pressureVesselStaleFamily(ID))).line).not.toMatch(HOLDS);
  });
  it("shows undetermined reserves instead of zero", async () => {
    const { line, page } = await rendered(laminate(NO_STRENGTHS), "pressureVessel", pressureVesselStaleFamily(ID));
    expect(line).not.toMatch(HOLDS);
    expect(page).toContain("nicht bestimmbar");
    expect(page).not.toMatch(/class="[^"]*\b(failed|failing)\b/);
  });
});

describe("spring-in and export", () => {
  it("names the change of the angle", async () => {
    const { line } = await rendered(laminate(), "springIn", springInStaleFamily(ID));
    expect(line).toContain("°");
    expect(line).not.toMatch(HOLDS);
  });
  // A turn of 90.42° is a corner of 89.58°: to say "90.42°" alone sends the
  // correction of the tool the wrong way.
  it("says whether the corner closes or opens, and to what inner angle", async () => {
    const store = laminate({ alpha_t_par: 0, alpha_t_nor: 0 });
    store.sub(springInInputFamily(ID), () => {});
    store.set(springInInputFamily(ID), (c) => ({ ...c, angle: 60, alphat_thick: 3e-5, base_temp: 20, hardening_temp: 180 }));
    const closing = await rendered(store, "springIn", springInStaleFamily(ID));
    expect(closing.line).toMatch(/schließt sich um 0,2\d+°/);
    expect(closing.line).toMatch(/Innenwinkel 119,7\d*°/);
    expect(closing.page).not.toContain("60,2");
    store.set(springInInputFamily(ID), (c) => ({ ...c, hardening_temp: -140 }));
    const opening = await rendered(store, "springIn", springInStaleFamily(ID));
    expect(opening.line).toMatch(/öffnet sich um 0,2\d+°/);
    expect(opening.line).toMatch(/Innenwinkel 120,2\d*°/);
  });
  it("names the solver and offers copy and download", async () => {
    const store = laminate();
    store.sub(solverSettingsAtom, () => {});
    store.set(solverSettingsAtom, (c) => ({ ...c, solver: "ls_dyna" as const }));
    const { line, page } = await rendered(store, "export", deckStaleFamily(ID));
    expect(line).toContain("LS-DYNA");
    expect(page).toContain("Kopieren");
    expect(page).toContain("Herunterladen");
  });
});
