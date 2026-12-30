import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createElement } from "react";
import { prerender } from "react-dom/static";
import { createStore, Provider } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { translate } from "../../i18n";
import { compareRows } from "../../lib/compare/rows";
import { keyFiguresOf, takeSnapshot } from "../../lib/compare/snapshot";
import { defaultMaterial, type LayerRow } from "../../lib/constants";
import { PLACE_KEYS } from "../../lib/failureMetric";
import type { RawData } from "../../lib/generated/RawData";
import { importProject, exportProject } from "../../lib/projectFile";
import { withSmallestReserve } from "../../lib/rawReserve";
import { buildReport } from "../../lib/report/build";
import { collectResults } from "../../lib/report/collect";
import { defaultFormats } from "../../lib/report/context";
import { defaultReportTemplate } from "../../lib/report/model";
import { parseReserves } from "../../lib/reserve";
import { failedPlies, reserveOf } from "../../lib/strengthVerdict";
import { evaluatePoint } from "../../lib/study/evaluate";
import { defaultMatrix, defaultSweep, defaultVariation } from "../../lib/study/model";
import { planMatrix } from "../../lib/study/plan";
import { planSweep } from "../../lib/study/sweep";
import { matrixTable } from "../../lib/study/tables";
import type { MatrixLayout } from "../../lib/study/plan";
import { checkName, CRITERIA, type CltResponse, type CriterionId } from "../../lib/types";
import { elamx, lastCall, loadCoreInThread } from "../../lib/wasm";
import { comparisonLoadChoiceAtom, comparisonVariantsAtom, snapshotsAtom, snapshotVariant } from "../../store/comparisonAtoms";
import { compareColumnsAtom } from "../../store/comparisonColumns";
import { cltStaleFamily } from "../../store/derivedAtoms";
import { caseVerdictsFamily, knownReservesFamily, plyMiddleFamily, strengthVerdictFamily } from "../../store/knownReservesAtoms";
import { addLaminateAtom, laminateConfigFamily, laminateIdsAtom, loadCasesOf, selectedLoadCaseFamily } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { loadProjectAtom, projectSnapshotAtom } from "../../store/projectAtoms";
import { planMessages, studyProjectAtom } from "../../store/studyRunAtoms";
import { StrengthSummary } from "../StrengthSummary";
import { LoadCasesDialog } from "./LoadCasesDialog";

// Every display of one load case: the same smallest reserve factor at the same
// place, whatever a ply is checked with and where - or none in any of them.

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
const de = (k: never, p: never) => translate("de", k, p);

async function markup(element: Parameters<typeof prerender>[0]): Promise<string> {
  const { prelude } = await prerender(createElement(Provider, { store }, element));
  return (await new Response(prelude).text()).replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
}

/** What each display says of the open load case. */
async function answers(id: string) {
  const config = store.get(laminateConfigFamily(id));
  const loadCase = loadCasesOf(config).find((c) => c.id === store.get(selectedLoadCaseFamily(id))) ?? loadCasesOf(config)[0];
  const list = caseVerdictsFamily(id);
  for (const atom of [strengthVerdictFamily(id), knownReservesFamily(id), cltStaleFamily(id), list]) store.sub(atom, () => {});
  await vi.waitFor(() => {
    expect(store.get(cltStaleFamily(id))).toBe(false);
    expect(store.get(strengthVerdictFamily(id))).not.toBeNull();
    expect(store.get(list).every((c) => c.verdict)).toBe(true);
  });
  const verdict = store.get(strengthVerdictFamily(id))!;
  const line = await markup(createElement(StrengthSummary, { laminateId: id }));
  const cases = await markup(createElement(LoadCasesDialog, { laminateId: id, onClose: () => {} }));

  const [request] = lastCall("compute_clt", id)!.args;
  const clt = parseReserves<CltResponse>(await elamx.compute_clt(String(request)));
  const materials = store.get(materialsAtom);
  const figures = keyFiguresOf(clt, materials);
  const snapshot = takeSnapshot("S", config, loadCase, materials, figures);
  store.set(snapshotsAtom, [snapshot]);
  store.set(comparisonVariantsAtom, [{ laminateId: id, loadCaseId: loadCase.id }, snapshotVariant(snapshot.id)]);
  store.set(comparisonLoadChoiceAtom, "own");
  store.sub(compareColumnsAtom, () => {});
  await vi.waitFor(() => expect(store.get(compareColumnsAtom).every((c) => c.verdict)).toBe(true));
  const columns = store.get(compareColumnsAtom);
  const minRf = compareRows(columns).find((r) => r.key === "minRf")!;

  const template = {
    ...defaultReportTemplate(),
    sections: ["layerResults" as const, "comparison" as const],
    laminates: [id],
    loadCases: "active" as const,
    detail: "results" as const,
  };
  const collected = await collectResults(template, store.get(projectSnapshotAtom), elamx, () => loadCase.id, {
    middles: (laminateId) => store.get(plyMiddleFamily(laminateId)),
  });
  const ctx = { t: de, locale: "de", formats: defaultFormats, metric: "rf", detail: "results" };
  const doc = buildReport(template, collected, ctx as never, { projectName: "", author: "", date: new Date(0), version: "" });
  const blocks = doc.sections.flatMap((s) => s.blocks);
  const rows = blocks.flatMap((b) => (b.t === "keyValue" ? b.rows : []));
  const row = (name: string) => rows.find(([key]) => key === name)?.[1];
  const comparison = blocks.flatMap((b) => (b.t === "table" && b.table.columns.some((c) => c.key === "nu") ? [b.table] : []))[0];

  const core = await loadCoreInThread();
  const project = store.get(studyProjectAtom);
  const matrix = planMatrix({ ...defaultMatrix(), laminates: [id], loadCases: [{ laminateId: id, loadCaseId: loadCase.id }] }, project, planMessages());
  const cells = matrix.points.map((p) => evaluatePoint(core, p));
  const factor = { ...defaultVariation("load"), from: 1, to: 2, steps: 2 };
  const sweep = planSweep({ ...defaultSweep(id), loadCaseId: loadCase.id, x: factor, outputs: ["min_rf"] }, project, planMessages());
  const [first] = sweep.points.map((p) => evaluatePoint(core, p));

  const raw = withSmallestReserve(JSON.parse(await elamx.compute_raw("compute_clt", String(request))) as RawData);
  return {
    verdict,
    line,
    cases,
    failed: failedPlies(clt),
    /** The reserve factor of every display that has it as a number. */
    reserves: {
      list: reserveOf(store.get(list).find((c) => c.loadCase.id === loadCase.id)!.verdict),
      comparison: minRf.value!(columns[0]),
      snapshot: minRf.value!(columns[1]),
      keyFigure: figures.min_rf ?? null,
      matrix: cells[0].ok ? (cells[0].values.min_rf ?? null) : NaN,
      matrixTable: matrixTable("", matrix.layout as MatrixLayout, cells, "rf", false, de as never).rows[0][1],
      sweep: first.ok ? (first.values.min_rf ?? null) : NaN,
      reportComparison: comparison.rows[0][7],
      reportSnapshot: comparison.rows[1][7],
      // The first number of the raw data, before any ply.
      raw: raw.quantities[0].values[0],
    },
    report: { rf: row("Maßgebender RF"), ply: row("Maßgebende Lage"), verdict: row("Festigkeit") ?? row("Festigkeit und Schub"), failed: row("Versagende Lagen"), text: JSON.stringify(blocks) },
    rawName: raw.quantities[0].name.de,
  };
}

type Answers = Awaited<ReturnType<typeof answers>>;

function same({ verdict, line, cases, reserves, report, rawName, failed }: Answers, what = "") {
  if (verdict.state !== "holds" && verdict.state !== "fails") {
    const { reportComparison, reportSnapshot, raw, ...numbers } = reserves;
    for (const [name, value] of Object.entries(numbers)) expect(value, `${name} ${what}`).toBeNull();
    const none = verdict.state === "unloaded" ? Infinity : "nicht bestimmbar";
    expect([reportComparison, reportSnapshot], what).toEqual([none, none]);
    expect(raw, what).toBe(verdict.state === "unloaded" ? "Infinity" : "NaN");
    expect(report.verdict, what).not.toMatch(/erfüllt/);
    expect(line, what).not.toMatch(/Festigkeit (nicht )?erfüllt/);
    return;
  }
  const { reserve, place, layerNumber } = verdict;
  for (const [name, value] of Object.entries(reserves)) {
    expect(typeof value, `${name} ${what}`).toBe("number");
    expect(Math.abs((value as number) / reserve - 1), `${name} ${what}: ${value} instead of ${reserve}`).toBeLessThan(1e-9);
  }
  expect(line, what).toContain(verdict.state === "holds" ? "Festigkeit erfüllt" : "Festigkeit nicht erfüllt");
  if (reserve < 1000) {
    expect(line, what).toContain(number(reserve));
    expect(cases, what).toContain(number(reserve));
    expect(report.rf, what).toBe(number(reserve));
  }
  expect(report.verdict, what).toBe(verdict.state === "holds" ? "erfüllt" : "nicht erfüllt");
  expect(report.failed, what).toMatch(new RegExp(`^${failed} / `));
  expect(rawName, what).toContain(`Lage ${layerNumber}`);
  if (place === "shear") {
    for (const said of [line, report.ply, rawName]) expect(said, what).toContain("interlaminarer Schub");
  } else {
    const surface = translate("de", PLACE_KEYS[place]);
    expect(report.ply, what).toBe(`Lage ${layerNumber}, ${surface}, ${checkName(verdict.criterion, verdict.level, de as never, "de")}`);
  }
}

/** Shear, and bending across the fibre: one side has more shear but also the
 *  compression under which Hashin sees more shear strength, the other less of
 *  it, so the middle is the worst. Compression along the fibre, as at 0 the
 *  formula for tension would count too, and that has the shear in it. */
function hashinPly(patch: object, factor = 1) {
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK", r_nor_com: 300, r_shear: 30, r_nor_ten: 60 }]);
  store.set(laminateIdsAtom, []);
  const id = store.set(addLaminateAtom, "m");
  store.set(laminateConfigFamily(id), (c) => ({
    ...c,
    symmetric: false,
    layers: [{ ...c.layers[0], angle: 0, thickness: 1, criterionId: "hashin", ...patch }],
    loadCases: [{ ...c.loadCases[0], dofValues: [-10, 0, 32, 0, 0.7, -0.7].map((n) => n * factor) }],
  }));
  return id;
}

describe("where the middle of a ply governs", () => {
  it.each([false, true])("everything says so (middles shown: %s)", async (shown) => {
    const id = hashinPly({});
    store.set(plyMiddleFamily(id), shown);
    const all = await answers(id);
    expect(all.verdict).toMatchObject({ state: "fails", layerNumber: 1, place: "middle" });
    expect(reserveOf(all.verdict)).toBeCloseTo(30 / 32, 9);
    expect(all.line).toContain("Lage 1 in der Schichtmitte");
    expect(all.report.text).toContain("RF Mitte");
    same(all);
  });

  it("with a second criterion and its load level too", async () => {
    const all = await answers(hashinPly({ criterionId: "fibre_failure", criterionLevel: 0.5, extraCriteria: ["hashin"], extraLevels: [0.9] }));
    expect(all.verdict).toMatchObject({ state: "holds", place: "middle", criterion: "hashin", level: 0.9 });
    expect(reserveOf(all.verdict)).toBeCloseTo(30 / 32 / 0.9, 9);
    same(all);
  });
});

describe("eLamX's example with two criteria, load levels and three load cases", () => {
  const FILE = readFileSync(
    fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/java/strengthexample1.elamx", import.meta.url)),
    "utf8",
  );
  it.each([false, true])("has the same answers everywhere (middles shown: %s)", async (middle) => {
    store.set(loadProjectAtom, await importProject(FILE));
    let checked = 0;
    const sheared: number[] = [];
    for (const id of store.get(laminateIdsAtom)) {
      if (store.get(laminateConfigFamily(id)).loadCases.length === 0) continue;
      store.set(plyMiddleFamily(id), middle);
      for (const { id: loadCase, transverse } of loadCasesOf(store.get(laminateConfigFamily(id)))) {
        store.set(selectedLoadCaseFamily(id), loadCase);
        const all = await answers(id);
        same(all);
        if (transverse) sheared.push(reserveOf(all.verdict)!);
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(2);
    // The shear, where the plies alone would give 1.776.
    expect(sheared.map(number)).toContain("1,027");
  });
});

/** Numbers that look random and are the same in every run. */
function dice(seed: number) {
  let state = seed;
  const next = () => {
    state = (state + 0x6d2b79f5) | 0;
    let x = Math.imul(state ^ (state >>> 15), 1 | state);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
  return {
    chance: (p: number) => next() < p,
    between: (a: number, b: number) => a + (b - a) * next(),
    of: <T,>(list: readonly T[]): T => list[Math.floor(next() * list.length)],
  };
}

function randomProject(seed: number) {
  const { chance, between, of } = dice(seed);
  const materials = ["a", "b"].map((id) => {
    const material = { ...defaultMaterial(), id, name: `M${id}` };
    const additional = { ...material.additional_values };
    const strong = !chance(0.1);
    additional["interlaminar.r13"] = strong ? between(30, 90) : 0;
    additional["interlaminar.r23"] = strong ? between(20, 60) : 0;
    return {
      ...material,
      e_par: between(40000, 180000),
      r_par_ten: chance(0.05) ? 0 : between(800, 2500),
      r_nor_ten: between(30, 80),
      r_nor_com: between(100, 250),
      r_shear: between(40, 120),
      additional_values: additional,
    };
  });
  store.set(materialsAtom, materials);
  store.set(laminateIdsAtom, []);
  const id = store.set(addLaminateAtom, "a");
  const criteria: CriterionId[] = CRITERIA.map((c) => c.id);
  const layers = Array.from({ length: Math.ceil(between(0, 6)) }, (_, i): LayerRow => {
    const criterionId = of(criteria);
    const extra = chance(0.4) ? [of(criteria.filter((c) => c !== criterionId))] : [];
    return {
      id: `l${i}`,
      name: "",
      angle: of([0, 45, -45, 90, 30]),
      thickness: of([0.125, 0.25, 0.5]),
      materialId: of(["a", "a", "b"]),
      criterionId,
      ...(chance(0.3) ? { criterionLevel: between(0.4, 1) } : {}),
      ...(extra.length > 0 ? { extraCriteria: extra, ...(chance(0.5) ? { extraLevels: [between(0.4, 1)] } : {}) } : {}),
    };
  });
  const thickness = layers.reduce((sum, l) => sum + l.thickness, 0);
  const load = () => (chance(0.4) ? 0 : between(-300, 300) * thickness);
  const loadCase = (index: number) => ({
    ...store.get(laminateConfigFamily(id)).loadCases[0],
    id: `c${index}`,
    name: `LF ${index}`,
    dofValues: [load(), load(), load(), load() / 10, load() / 10, load() / 10],
    deltaT: chance(0.2) ? -100 : 0,
    ...(chance(0.15) ? { keepHygrothermalConstant: true } : {}),
    ...(chance(0.6) ? { transverse: { q_x: between(-60, 60) * thickness, q_y: chance(0.5) ? between(-60, 60) * thickness : 0 } } : {}),
  });
  store.set(laminateConfigFamily(id), (c) => ({ ...c, layers, symmetric: chance(0.5), loadCases: [loadCase(1), loadCase(2)] }));
  store.set(selectedLoadCaseFamily(id), of(["c1", "c2"]));
  store.set(plyMiddleFamily(id), chance(0.5));
  return id;
}

describe("200 random projects", () => {
  it("have one smallest reserve factor each, in every display and after saving", { timeout: 300_000 }, async () => {
    const places: Record<string, number> = {};
    for (let seed = 1; seed <= 200; seed++) {
      // Every tenth is a ply whose middle is its worst place, at a random load.
      const id = seed % 10 === 0 ? hashinPly({}, dice(seed).between(0.8, 1.2)) : randomProject(seed);
      const all = await answers(id);
      same(all, `(project ${seed})`);
      const key = "place" in all.verdict ? all.verdict.place : all.verdict.state;
      places[key] = (places[key] ?? 0) + 1;
      if (seed % 20 === 1) {
        const again = await importProject(await exportProject(store.get(projectSnapshotAtom)));
        expect(again.laminates[0].loadCases.map((c) => c.transverse)).toEqual(loadCasesOf(store.get(laminateConfigFamily(id))).map((c) => c.transverse));
      }
    }
    // The projects reach every place, or the test would say little.
    for (const place of ["upper", "middle", "lower", "shear", "missingStrengths"]) expect(places[place] ?? 0, JSON.stringify(places)).toBeGreaterThan(3);
  });
});
