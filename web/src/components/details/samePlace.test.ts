import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createElement } from "react";
import { prerender } from "react-dom/static";
import { createStore, Provider } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { translate } from "../../i18n";
import { translateDetail } from "../../i18n/details";
import { defaultMaterial } from "../../lib/constants";
import { criticalLayerIndex, governingSurface, PLACE_KEYS } from "../../lib/failureMetric";
import type { RawData } from "../../lib/generated/RawData";
import type { StrengthResult } from "../../lib/generated/StrengthResult";
import { importProject } from "../../lib/projectFile";
import { buildReport } from "../../lib/report/build";
import { collectResults } from "../../lib/report/collect";
import { defaultFormats } from "../../lib/report/context";
import { defaultReportTemplate } from "../../lib/report/model";
import { checkName } from "../../lib/types";
import { elamx, lastCall } from "../../lib/wasm";
import { cltStaleFamily, layerContributionsFamily } from "../../store/derivedAtoms";
import { plyMiddleFamily, shearDetail, strengthDetail } from "../../store/detailAtoms";
import { knownReservesFamily } from "../../store/knownReservesAtoms";
import { addLaminateAtom, laminateConfigFamily, laminateIdsAtom, loadCasesOf, selectedLoadCaseFamily } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { loadProjectAtom, projectSnapshotAtom } from "../../store/projectAtoms";
import { StrengthSummary } from "../StrengthSummary";

// The page, the report and the raw data of one load case: the same smallest
// reserve factor at the same place, whatever a ply is checked with and where.

vi.hoisted(() => {
  const media = { matches: false, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("window", { localStorage, matchMedia: () => media, addEventListener: () => {}, removeEventListener: () => {} });
});

type Store = ReturnType<typeof createStore>;
let store: Store;
beforeEach(() => {
  localStorage.clear();
  store = createStore();
  store.sub(materialsAtom, () => {});
});

const number = (value: number) => value.toFixed(3).replace(".", ",");

async function answers(id: string) {
  const middle = store.get(plyMiddleFamily(id));
  for (const atom of [knownReservesFamily(id), layerContributionsFamily(id), strengthDetail.result(id), shearDetail.result(id)]) store.sub(atom, () => {});
  await vi.waitFor(() => {
    expect(store.get(cltStaleFamily(id))).toBe(false);
    const layers = store.get(knownReservesFamily(id))?.layers;
    expect(layers?.length).toBeGreaterThan(0);
    expect(layers!.every((l) => !!l.middle)).toBe(middle);
    expect(store.get(strengthDetail.stale(id))).toBe(false);
    expect(store.get(shearDetail.result(id)).state).toBe("hasData");
  });
  const layers = store.get(knownReservesFamily(id))!.layers;
  const critical = layers[criticalLayerIndex(layers)];
  const governing = governingSurface(critical);

  const { prelude } = await prerender(createElement(Provider, { store }, createElement(StrengthSummary, { laminateId: id })));
  const line = (await new Response(prelude).text()).replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");

  const loadCase = loadCasesOf(store.get(laminateConfigFamily(id))).find((c) => c.id === store.get(selectedLoadCaseFamily(id))) ?? loadCasesOf(store.get(laminateConfigFamily(id)))[0];
  const template = { ...defaultReportTemplate(), sections: ["layerResults" as const], laminates: [id], loadCases: "active" as const, detail: "results" as const };
  const collected = await collectResults(template, store.get(projectSnapshotAtom), elamx, () => loadCase.id, {
    middles: (laminateId) => store.get(plyMiddleFamily(laminateId)),
  });
  const ctx = { t: (k: never, p: never) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf", detail: "results" };
  const doc = buildReport(template, collected, ctx as never, { projectName: "", author: "", date: new Date(0), version: "" });
  const blocks = doc.sections.flatMap((s) => s.blocks);
  const rows = blocks.flatMap((b) => (b.t === "keyValue" ? b.rows : []));
  const row = (name: string) => rows.find(([key]) => key === name)?.[1];

  const [request] = lastCall("compute_strength", id)!.args;
  const raw = JSON.parse(await elamx.compute_raw("compute_strength", String(request))) as RawData;
  return {
    place: { layer: critical.layer_number, position: governing.position, criterion: governing.criterion, level: governing.level ?? 1, rf: governing.rf.minimal_reserve_factor },
    line,
    report: {
      // With transverse forces the first line is that of plies and shear.
      rf: row(translateDetail("de", "shear.plies", { metric: "RF" })) ?? row("Maßgebender RF"),
      overall: row("Maßgebender RF")!,
      ply: row("Maßgebende Lage"),
      verdict: row("Festigkeit"),
      text: JSON.stringify(blocks),
    },
    raw: {
      critical: (raw.result as StrengthResult).critical,
      rfMin: raw.quantities.find((q) => q.id.endsWith("rf_min"))!.values[0],
    },
  };
}

type Answers = Awaited<ReturnType<typeof answers>>;
/** What the report says of the plies is what the page has found. */
function sameInReport({ place, report }: Answers) {
  expect(report.rf).toBe(number(place.rf));
  const surface = translate("de", PLACE_KEYS[place.position]);
  const criterion = checkName(place.criterion, place.level, (k, p) => translate("de", k, p), "de");
  expect(report.ply).toBe(`Lage ${place.layer}, ${surface}, ${criterion}`);
}
function sameInRawData({ place, raw }: Answers) {
  expect(raw.rfMin).toBeCloseTo(place.rf, 12);
  const position = { upper: "top", middle: "middle", lower: "bottom" }[place.position];
  expect(raw.critical).toMatchObject({ layer_number: place.layer, position, criterion: place.criterion });
  expect(raw.critical.level ?? 1).toBe(place.level);
}

/** Compression across the fibre and shear, both changing over the ply: Hashin
 *  sees more shear strength under compression, so the middle is the worst. */
function hashinPly(patch: object) {
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK", r_nor_com: 300, r_shear: 30, r_nor_ten: 60 }]);
  store.set(laminateIdsAtom, []);
  const id = store.set(addLaminateAtom, "m");
  store.set(laminateConfigFamily(id), (c) => ({
    ...c,
    symmetric: false,
    layers: [{ ...c.layers[0], angle: 0, thickness: 1, criterionId: "hashin", ...patch }],
    loadCases: [{ ...c.loadCases[0], dofValues: [0, -38, 32, 0, 1, -4] }],
  }));
  return id;
}

describe("where the middle of a ply governs", () => {
  it("page, report and raw data say so", async () => {
    const id = hashinPly({});
    const surfaces = await answers(id);
    expect(surfaces.place.position).not.toBe("middle");
    expect(surfaces.line).toContain("Festigkeit erfüllt");
    sameInReport(surfaces);

    store.set(plyMiddleFamily(id), true);
    const all = await answers(id);
    expect(all.place).toMatchObject({ layer: 1, position: "middle" });
    expect(all.place.rf).toBeCloseTo(30 / 32, 9);
    expect(all.line).toContain("Festigkeit nicht erfüllt");
    expect(all.line).toContain(number(all.place.rf));
    expect(all.line).toContain("Lage 1 in der Schichtmitte");
    sameInReport(all);
    expect(all.report.verdict).toBe("nicht erfüllt");
    expect(all.report.text).toContain("RF Mitte");
    expect(all.report.text).toContain('"1 / 1"');
    sameInRawData(all);
  });

  it("with a second criterion and its load level too", async () => {
    const id = hashinPly({ criterionId: "fibre_failure", criterionLevel: 0.5, extraCriteria: ["hashin"], extraLevels: [0.9] });
    store.set(plyMiddleFamily(id), true);
    const all = await answers(id);
    expect(all.place).toMatchObject({ position: "middle", criterion: "hashin", level: 0.9 });
    expect(all.place.rf).toBeCloseTo(30 / 32 / 0.9, 9);
    expect(all.line).toContain("Festigkeit erfüllt");
    expect(all.line).toContain(number(all.place.rf));
    sameInReport(all);
    sameInRawData(all);
  });
});

describe("eLamX's example with two criteria, load levels and three load cases", () => {
  const FILE = readFileSync(
    fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/java/strengthexample1.elamx", import.meta.url)),
    "utf8",
  );
  it.each([false, true])("has the same answers everywhere (middle: %s)", async (middle) => {
    store.set(loadProjectAtom, await importProject(FILE));
    let checked = 0;
    for (const id of store.get(laminateIdsAtom)) {
      const config = store.get(laminateConfigFamily(id));
      if (!config.layers.some((l) => l.extraCriteria)) continue;
      expect(config.layers.some((l) => l.criterionLevel !== undefined || l.extraLevels)).toBe(true);
      store.set(plyMiddleFamily(id), middle);
      for (const { id: loadCase, transverse } of loadCasesOf(config)) {
        store.set(selectedLoadCaseFamily(id), loadCase);
        const all = await answers(id);
        sameInReport(all);
        expect(all.raw.rfMin).toBeCloseTo(all.place.rf, 12);
        if (middle) sameInRawData(all);
        const [overall, shear] = all.report.overall.split(" (");
        expect(all.line).toContain(overall);
        expect(shear !== undefined).toBe(transverse !== undefined);
        if (shear) expect(all.line).toContain(shear.slice(0, -1));
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(2);
  });
});
