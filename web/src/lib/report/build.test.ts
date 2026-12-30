// The report of the golden reference project, built with the real core: its
// structure - sections, headings, tables, figures, formulas - pinned as a
// snapshot, without a pixel of layout. Set REPORT_PDF_OUT to render it (with
// its figures left out, which need a browser) for a look.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, test } from "vitest";
import { importProject } from "../projectFile";
import { elamx } from "../wasm";
import { translate } from "../../i18n";
import { calculationsOf, collectResults } from "./collect";
import { buildReport } from "./build";
import { defaultFormats, type ReportContext } from "./context";
import { defaultReportTemplate, SECTION_KINDS, type Block, type ReportDoc, type ReportTemplate } from "./model";
import { BatchClient } from "../batchClient";
import { planStudy } from "../study/plan";
import { defaultMatrix, defaultSweep, defaultVariation, type StudyDef } from "../study/model";
import type { PointResult } from "../study/evaluate";
import { defaultCutoutInput } from "../../store/cutoutAtoms";
import { defaultVibrationInput } from "../../store/vibrationAtoms";

const REFERENCE = readFileSync(
  fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/reference.elamx", import.meta.url)),
  "utf8",
);

function outline(doc: ReportDoc) {
  const describeBlock = (b: Block): string => {
    switch (b.t) {
      case "heading":
        return `h${b.level} ${b.text}`;
      case "table":
        return `table ${b.table.title} (${b.table.columns.length}x${b.table.rows.length})`;
      case "figure":
        return `figure ${b.request?.kind ?? "?"}: ${b.caption}`;
      case "formula":
        return `formula ${b.title}${b.substituted ? " +values" : ""}`;
      case "keyValue":
        return `keyValue ${b.rows.map((r) => r[0]).join(" | ")}`;
      default:
        return b.t;
    }
  };
  return doc.sections.map((s) => ({ id: s.id, title: s.title, blocks: s.blocks.map(describeBlock) }));
}

async function referenceReport(template: ReportTemplate, locale: "de" | "en" = "de") {
  const project = await importProject(REFERENCE);
  const ctx: ReportContext = {
    t: (k, p) => translate(locale, k, p),
    locale,
    formats: defaultFormats,
    metric: "rf",
    detail: template.detail,
  };
  const collected = await collectResults(template, project, elamx, () => undefined);
  return buildReport(template, collected, ctx, {
    projectName: "reference",
    author: "",
    date: new Date(Date.UTC(2026, 8, 24)),
    version: "0.2.0 (test)",
  });
}

const FULL: ReportTemplate = {
  name: "",
  sections: [...SECTION_KINDS],
  // GM-Kriterien (every criterion, LPF, buckling) and GM-SymMittellage
  // (symmetric with a middle ply, more buckling and an LPF of its own).
  laminates: ["00000000-0000-4000-8000-00000000000a", "00000000-0000-4000-8000-00000000001a"],
  loadCases: "active",
  detail: "derivation",
  paper: "a4",
  author: "",
  signature: true,
};

describe("the reference project's report", () => {
  test("has the structure the template asks for", async () => {
    const doc = await referenceReport(FULL);
    expect(outline(doc)).toMatchSnapshot();
    expect(doc.meta.header.map(([k]) => k)).toEqual([
      "Projekt",
      "Laminate",
      "Versagenskriterien",
      "Lastfälle",
      "Einheiten",
      "Detailgrad",
      "Datum",
      "Programmversion",
    ]);
    // O9: the laminate in its condensed notation.
    expect(doc.meta.header[1][1]).toContain("GM-SymMittellage  [");
    if (process.env.REPORT_PDF_OUT) {
      const { renderPdf } = await import("./pdf/render");
      const { installPdfDom } = await import("../../test/pdfDom");
      const { reportFonts } = await import("../../test/reportFonts");
      const fonts = reportFonts();
      const bytes = await renderPdf(doc, { fonts, parseSvg: installPdfDom(fonts), locale: "de", formats: defaultFormats });
      writeFileSync(process.env.REPORT_PDF_OUT, bytes);
    }
  }, 120000);

  test("leaves the derivation out of a results-only report", async () => {
    const doc = await referenceReport({ ...FULL, detail: "results", laminates: [FULL.laminates[0]] });
    expect(doc.sections.flatMap((s) => s.blocks).some((b) => b.t === "formula")).toBe(false);
  }, 120000);

  test("covers every load case when asked, and nothing it was not asked for", async () => {
    const doc = await referenceReport(
      { ...FULL, sections: ["layerResults"], loadCases: "all", laminates: [FULL.laminates[0]] },
      "en",
    );
    expect(doc.sections.map((s) => s.id)).toEqual(["overview", "laminate:00000000-0000-4000-8000-00000000000a"]);
    const headings = doc.sections[1].blocks.filter((b) => b.t === "heading" && b.level === 2);
    expect(headings.map((h) => (h as { text: string }).text)).toEqual([
      "Ply results, load case GM-Krit-Zug",
      "Ply results, load case GM-Krit-Druck",
      "Ply results, load case GM-Krit-Schub",
      "Ply results, load case GM-Krit-Biegung",
      "Ply results, load case GM-Krit-Kombiniert",
    ]);
  }, 120000);

  test("has every calculation of a laminate, and names those ticked off", async () => {
    const id = FULL.laminates[0];
    const reference = await importProject(REFERENCE);
    const project = { ...reference, cutouts: { ...reference.cutouts, [id]: defaultCutoutInput() } };
    const bucklings = calculationsOf(project, project.laminates.find((l) => l.id === id)!, "buckling");
    expect(bucklings.length).toBeGreaterThan(1);
    const ctx: ReportContext = { t: (k, p) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf", detail: "results" };
    const template = { ...defaultReportTemplate(), laminates: [id] };
    const report = async (without: string[] = []) => {
      const collected = await collectResults(template, project, elamx, () => undefined, { without });
      const doc = buildReport(template, collected, ctx, { projectName: "r", author: "", date: new Date(0), version: "t" });
      return doc.sections.flatMap((s) => s.blocks);
    };
    const headings = (blocks: Block[]) => blocks.flatMap((b) => (b.t === "heading" && b.level === 2 ? [b.text] : []));
    const title = translate("de", "report.section.buckling");
    const full = await report();
    for (const { name } of bucklings) expect(headings(full)).toContain(`${title}: ${name}`);
    // Every load case without having to ask for it.
    expect(headings(full).filter((h) => h.startsWith("Lagenergebnisse"))).toHaveLength(5);
    expect(headings(full)).toContain("Ausschnitt");
    expect(full.some((b) => b.t === "paragraph" && b.text.startsWith("Nicht im Bericht"))).toBe(false);
    // What is ticked off is out, only that, and named.
    const rest = await report([bucklings[1].key]);
    expect(rest.at(-1)).toEqual({ t: "paragraph", text: `Nicht im Bericht enthalten: Plattenbeulen: ${bucklings[1].name}.` });
    const less = headings(rest);
    expect(less).not.toContain(`${title}: ${bucklings[1].name}`);
    expect(less).toHaveLength(headings(full).length - 1);
  }, 120000);

  test("hands the canvas figures their data: mode shape, deflection and failure body", async () => {
    const project = await importProject(REFERENCE);
    // The reference has no vibration on a laminate that can vibrate; one with
    // the module's defaults stands in.
    const symmetric = FULL.laminates[1];
    const withVibration = {
      ...project,
      // One calculation of each kind is enough here.
      laminates: project.laminates.map((l) => ({ ...l, carryOver: {} })),
      vibrations: { ...project.vibrations, [symmetric]: { ...defaultVibrationInput() } },
    };
    const template = { ...FULL, laminates: [symmetric], detail: "results" as const };
    const ctx: ReportContext = { t: (k, p) => translate("en", k, p), locale: "en", formats: defaultFormats, metric: "rf", detail: "results" };
    const collected = await collectResults(template, withVibration, elamx, () => undefined);
    const doc = buildReport(template, collected, ctx, { projectName: "r", author: "", date: new Date(0), version: "t" });
    const requests = doc.sections
      .flatMap((s) => s.blocks)
      .flatMap((b) => (b.t === "figure" && b.request ? [b.request] : []));
    const plates = requests.flatMap((r) => (r.kind === "plate" ? [r] : []));
    // Buckling and vibration on the modules' 41-point grid, the deflection on 81.
    expect(plates.map((p) => [p.plate.surface.length, p.plate.surface[0].length])).toEqual([
      [41, 41],
      [41, 41],
      [81, 81],
    ]);
    for (const p of plates) {
      expect(p.plate.thickness).toBeGreaterThan(0);
      expect(p.plate.plyBoundaries.length).toBeGreaterThan(2);
    }
    expect(plates[0].plate.load).toEqual({ kind: "inPlane", nx: expect.any(Number), ny: expect.any(Number), nxy: expect.any(Number) });
    expect(plates[2].plate.load?.kind).toBe("transverse");
    // The deflection's scale is anchored at zero and reaches the extreme.
    expect(plates[2].legend.anchor).toBeCloseTo(0.5);
    const bodies = requests.flatMap((r) => (r.kind === "failureBody" ? [r] : []));
    expect(bodies).toHaveLength(1);
    expect(bodies[0].bodies[0].patches?.flat().length).toBeGreaterThan(10);
    expect(bodies[0].markers.map((m) => m.label)).toEqual(["top", "bottom"]);
  }, 120000);

  test("says that a reserve cannot be determined without strengths, and draws none", async () => {
    const reference = await importProject(REFERENCE);
    const laminates = [FULL.laminates[0]];
    const project = {
      ...reference,
      materials: reference.materials.map((m) => ({ ...m, r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0, additional_values: { ...m.additional_values, "max_strain.eps_x": 0, "max_strain.eps_y": 0, "max_strain.gamma_xy": 0 } })),
      comparison: [{ laminateId: laminates[0], loadCaseId: reference.laminates.find((l) => l.id === laminates[0])!.loadCases[0].id }],
    };
    expect(project.lastPlyFailures[laminates[0]]).toBeDefined();
    const sections: ReportTemplate["sections"] = ["layerResults", "failureSequence", "comparison"];
    const template = { ...FULL, laminates, sections, detail: "derivation" as const };
    const ctx: ReportContext = { t: (k, p) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf", detail: "derivation" };
    const collected = await collectResults(template, project, elamx, () => undefined);
    const doc = buildReport(template, collected, ctx, { projectName: "r", author: "", date: new Date(0), version: "t" });
    const blocks = doc.sections.flatMap((s) => s.blocks);
    const text = JSON.stringify(blocks.filter((b) => b.t !== "figure"));
    expect(text).toContain("Festigkeitswerte fehlen bei");
    expect(text).toContain("nicht bestimmbar");
    expect(text).not.toContain("⌖");
    expect(text).not.toContain("0,000");
    expect(text).not.toContain("infty");
    const kinds = blocks.flatMap((b) => (b.t === "figure" && b.request ? [b.request.kind] : []));
    for (const kind of ["reserveFactor", "failureBody", "sequence"]) expect(kinds).not.toContain(kind);
    const reserves = blocks.flatMap((b) =>
      b.t === "table"
        ? b.table.columns.flatMap((c, i) => (c.category === "reserveFactor" ? b.table.rows.map((r) => r[i]) : []))
        : [],
    );
    expect(reserves.length).toBeGreaterThan(0);
    expect(reserves.filter((v) => typeof v === "number")).toEqual([]);
  }, 120000);

  test("contains the studies: a matrix as a table, a sweep as a table and a chart per output", async () => {
    const project = await importProject(REFERENCE);
    const [first, second] = project.laminates;
    const studies: StudyDef[] = [
      { id: "m", name: "Matrix", kind: "matrix", matrix: { ...defaultMatrix(), laminates: [first.id, second.id] } },
      {
        id: "s",
        name: "Winkel",
        kind: "sweep",
        sweep: { ...defaultSweep(first.id), x: { ...defaultVariation("angle"), steps: 7 }, outputs: ["min_rf", "ex"] },
      },
    ];
    const ctx: ReportContext = { t: (k, p) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf", detail: "results" };
    const client = new BatchClient({ createWorker: () => null });
    const template = { ...FULL, sections: ["studies" as const] };
    const collected = await collectResults(template, { ...project, studies }, elamx, () => undefined, { studies: {
      plan: (study) => planStudy(study, project, { lpfNeedsLoads: "", fractionsExceedOne: "", fractionsUndetermined: "", noLayers: "" }),
      run: async (_study, plan) => {
        const points: (PointResult | undefined)[] = [];
        await client.run({ kind: "points", points: plan.points }, { onPoint: (i, v) => (points[i] = v) }).promise;
        return points;
      },
    } });
    const doc = buildReport(template, collected, ctx, { projectName: "r", author: "", date: new Date(0), version: "t" });
    const section = outline(doc).at(-1)!;
    expect(section.id).toBe("studies");
    expect(section.blocks).toEqual([
      "h2 Matrix",
      "paragraph",
      expect.stringMatching(/^table Matrix \(RF\) \(\d+x2\)$/),
      "h2 Winkel",
      "paragraph",
      "table Winkel (3x7)",
      expect.stringMatching(/^figure sweep: Winkel: /),
      expect.stringMatching(/^figure sweep: Winkel: Ex/),
    ]);
    // Every matrix cell of the second laminate computed. The first has a ply
    // whose biaxial strength cannot be, so there is no smallest reserve -
    // except where its other plies fail already.
    const matrix = doc.sections.at(-1)!.blocks[2] as Extract<Block, { t: "table" }>;
    expect(matrix.table.rows.map(([, ...cells]) => cells.map((c) => c !== null))).toEqual([Array.from({ length: 8 }, (_, i) => i === 6), Array(8).fill(true)]);
  }, 120000);
});
