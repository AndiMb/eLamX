// The report of a load case with transverse forces: the shear between the
// plies is part of whether it holds, so it must not be left out.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { translate, type Locale } from "../../i18n";
import { importProject } from "../projectFile";
import { elamx } from "../wasm";
import { buildReport } from "./build";
import { collectResults, type ReportCompute } from "./collect";
import { defaultFormats } from "./context";
import { defaultReportTemplate, type Block, type ReportTemplate } from "./model";

const FILE = readFileSync(
  fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/java/strengthexample1.elamx", import.meta.url)),
  "utf8",
);

const STRENGTHS = ["interlaminar.r13", "interlaminar.r23", "interlaminar.r33t"];

async function report(locale: Locale, change: { q?: number; bare?: boolean; compute?: Partial<ReportCompute> } = {}) {
  const project = await importProject(FILE);
  const config = project.laminates.find((l) => l.loadCases.some((c) => c.transverse))!;
  const loadCase = config.loadCases.find((c) => c.transverse)!;
  if (change.q !== undefined) loadCase.transverse = { q_x: change.q, q_y: 0 };
  if (change.bare) {
    for (const m of project.materials) {
      m.additional_values = Object.fromEntries(Object.entries(m.additional_values).filter(([key]) => !STRENGTHS.includes(key)));
    }
  }
  const template: ReportTemplate = {
    ...defaultReportTemplate(),
    sections: ["loadCases", "layerResults"],
    laminates: [config.id],
    loadCases: "active",
    detail: "results",
  };
  const compute = Object.assign(Object.create(elamx) as ReportCompute, change.compute);
  const collected = await collectResults(template, project, compute, () => loadCase.id);
  const ctx = { t: (k: never, p: never) => translate(locale, k, p), locale, formats: defaultFormats, metric: "rf" as const, detail: "results" as const };
  const doc = buildReport(template, collected, ctx as never, { projectName: "", author: "", date: new Date(0), version: "" });
  const blocks = doc.sections.flatMap((s) => s.blocks);
  return { blocks, rows: blocks.flatMap((b: Block) => (b.t === "keyValue" ? b.rows : [])), text: JSON.stringify(blocks), clt: collected.laminates[0].cases[0].clt! };
}

describe("a plate with an allowable deflection in the report", () => {
  it.each([
    [1e-4, "nicht erfüllt"],
    [1000, "erfüllt"],
    [0, null],
  ])("is in the overview with it: %s mm", async (allowable, state) => {
    const project = await importProject(readFileSync(fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/reference.elamx", import.meta.url)), "utf8"));
    const [id, input] = Object.entries(project.deformations)[0];
    input.max_displacement_z = allowable;
    // Small enough for a linear calculation.
    for (const load of input.loads) load.force = 1e-5;
    const template: ReportTemplate = { ...defaultReportTemplate(), sections: ["deformation"], laminates: [id], detail: "results" };
    const collected = await collectResults(template, project, elamx, () => "");
    const ctx = { t: (k: never, p: never) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf" as const, detail: "results" as const };
    const { sections } = buildReport(template, collected, ctx as never, { projectName: "", author: "", date: new Date(0), version: "" });
    const table = sections.find((s) => s.id === "overview")?.blocks[0];
    // The laminate has a second plate, with a limit of its own.
    const row = (table as Extract<Block, { t: "table" }>).table.rows.find((r) => r[1] !== "Durchbiegung: GM-Verformung-Grenze");
    if (state === null) return expect(row).toBeUndefined();
    if (!row) throw new Error("no row");
    const outcome = collected.laminates[0].deformation[0].outcome;
    const most = "result" in outcome ? Math.abs(outcome.result.max_deflection) : NaN;
    expect(row[2]).toBeCloseTo(allowable / most, 9);
    expect(row[3]).toBe(state);
    expect(row[4]).toMatch(/^\|w\|max = .* mm · Grenze /);
  });
});

/** The first table: what is checked, what comes of it, and what governs. */
function overview(blocks: Block[]) {
  const [first] = blocks;
  if (first.t !== "table") throw new Error("no overview");
  const [, check, , state, detail] = first.table.rows[0];
  return [check, state, detail];
}

describe("a load case with transverse forces in the report", () => {
  it.each([
    ["de", "Interlaminarer Schub", "Festigkeit und Schub"],
    ["en", "Interlaminar shear", "Strength incl. shear"],
  ] as const)("shows the shear and what follows from it (%s)", async (locale, title, verdict) => {
    const { blocks, rows, clt } = await report(locale);
    const shear = clt.interlaminar!;
    const tables = blocks.flatMap((b) => (b.t === "table" ? [b.table] : []));
    const between = tables.find((table) => table.title.startsWith(title))!;
    expect(between.rows).toHaveLength(shear.plies.length);
    expect(between.rows.map((r) => r[4])).toEqual(shear.plies.map((p) => p.reserve_factor));
    expect(tables[1].columns.map((c) => c.label)).toEqual(expect.arrayContaining(["Qx", "Qy"]));
    expect(rows.map(([name]) => name)).toContain(verdict);
    // The strength of the plies alone is not called the strength.
    expect(rows.map(([name]) => name)).not.toContain(translate(locale, "report.results.verdict"));
  });

  it("fails where only the shear does, and names it", async () => {
    const { rows, blocks } = await report("de", { q: 1e5 });
    expect(rows).toContainEqual(["Festigkeit und Schub", "nicht erfüllt"]);
    expect(rows.find(([name]) => name === "Maßgebende Lage")![1]).toMatch(/interlaminarer Schub, Lage \d+/);
    expect(overview(blocks)).toEqual([expect.stringMatching(/^Festigkeit und Schub, /), "nicht erfüllt", expect.stringMatching(/^interlaminarer Schub, Lage \d+/)]);
  });

  it("is not determinable without the strengths for it", async () => {
    const { rows, text, blocks } = await report("de", { bare: true });
    expect(overview(blocks)[1]).toBe("nicht vollständig nachgewiesen");
    expect(rows).toContainEqual(["Festigkeit und Schub", "nicht bestimmbar"]);
    expect(text).toContain("Kennwert fehlt");
  });

  it("is never positive where the shear could not be checked", async () => {
    const { rows, text } = await report("de", {
      compute: {
        compute_clt: async (request) => {
          const { interlaminar: _, ...clt } = JSON.parse(await elamx.compute_clt(request));
          return JSON.stringify({ ...clt, interlaminar_error: { code: "core", message: "kaputt" } });
        },
      },
    });
    expect(rows.find(([name]) => name === "Festigkeit und Schub")![1]).not.toBe("erfüllt");
    expect(text).toContain("kaputt");
  });
});
