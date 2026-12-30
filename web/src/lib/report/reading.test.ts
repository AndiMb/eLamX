// What a reader takes from the report: the inputs as they were entered, and
// no governing ply where nothing governs.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import { translate } from "../../i18n";
import { defaultCutoutInput } from "../../store/cutoutAtoms";
import { loadCasesOf } from "../../store/laminateAtoms";
import { defaultPressureVesselInput } from "../../store/pressureVesselAtoms";
import { toDisplayTable } from "../export/table";
import { importProject } from "../projectFile";
import { elamx } from "../wasm";
import { buildReport } from "./build";
import { collectResults } from "./collect";
import { defaultFormats } from "./context";
import { defaultReportTemplate, type Block, type ReportTemplate } from "./model";

const example = (name: string) =>
  importProject(readFileSync(fileURLToPath(new URL(`../../../../elamx-core/core/tests/golden/java/${name}example1.elamx`, import.meta.url)), "utf8"));
type Project = Awaited<ReturnType<typeof example>>;

async function blocksOf(project: Project, sections: ReportTemplate["sections"], locale: "de" | "en" = "de"): Promise<Block[]> {
  const template = { ...defaultReportTemplate(), sections };
  const collected = await collectResults(template, project, elamx, () => undefined);
  return buildReport(
    template,
    collected,
    { t: (key, params) => translate(locale, key, params), locale, formats: defaultFormats, metric: "rf", detail: "results" },
    { projectName: "", author: "", date: new Date(0), version: "" },
  ).sections.flatMap((s) => s.blocks);
}
const rows = (blocks: Block[]) => blocks.flatMap((b) => (b.t === "keyValue" ? b.rows : []));
const tables = (blocks: Block[]) => blocks.flatMap((b) => (b.t === "table" ? [toDisplayTable(b.table, { locale: "de", formats: defaultFormats })] : []));

/** The first laminate of the notch example, under `dofValues`. */
async function laminate(dofValues: number[], useStrain = dofValues.map(() => false)): Promise<Project> {
  const project = await example("notch");
  const [first] = project.laminates;
  const [loadCase] = loadCasesOf(first);
  return { ...project, cutouts: {}, laminates: [{ ...first, carryOver: {}, loadCases: [{ ...loadCase, dofValues, useStrain }] }] };
}

it("shows an input as the number that was entered", async () => {
  const project = await laminate([12345.6, 0.000980602345678, 0, 0, 0, 0], [false, true, false, false, false, false]);
  const [{ id }] = project.laminates;
  const cases = tables(await blocksOf(project, ["loadCases"]))[0].rows[0];
  expect(cases).toContain("12345,6");
  expect(cases).toContain("εy = 9,806023E-4");

  const parts = rows(
    await blocksOf(
      {
        ...project,
        cutouts: { [id]: { ...defaultCutoutInput(), n_x: 123456.7 } },
        pressureVessels: { [id]: { ...defaultPressureVesselInput(), pressure: 0.05, radius: 100.0004, radius_type: "Mean" } },
      },
      ["proofs"],
    ),
  ).map(([, value]) => value);
  expect(parts).toContain("nₓ = 123456,7 N/mm");
  expect(parts).toContain("0,05 MPa");
  expect(parts.some((v) => v.startsWith("100,0004 mm"))).toBe(true);
});

it("sets the units of the single values, and marks their symbols", async () => {
  const blocks = await blocksOf(await example("profile"), ["proofs"]);
  const values = blocks.flatMap((b) => (b.t === "table" && b.table.columns.some((c) => c.key === "symbol") ? [b.table] : []))[0];
  expect(values.columns.find((c) => c.key === "symbol")!.notation).toBe(true);
  const units = values.rows.map((r) => r[3]);
  expect(units).toContain("Nmm²");
  expect(units.join()).not.toContain("^");
});

it.each([
  ["de", "kein Nachweis, die Last fehlt"],
  ["en", "not checked, there is no load"],
] as const)("names no governing ply without a load (%s)", async (locale, answer) => {
  const idle = await blocksOf(await laminate([0, 0, 0, 0, 0, 0]), ["layerResults"], locale);
  const said = rows(idle);
  expect(said.map(([, value]) => value)).toEqual([answer]);
  expect(tables(idle).flatMap((t) => t.rows.flat()).join()).not.toContain("⌖");
  expect(idle.filter((b) => b.t === "figure").map((b) => b.request!.kind)).toEqual(["sheet"]);

  const loaded = await blocksOf(await laminate([100, 0, 0, 0, 0, 0]), ["layerResults"], locale);
  expect(rows(loaded).map(([label]) => label)).toContain(translate(locale, "layerResults.critical"));
  expect(tables(loaded).flatMap((t) => t.rows.flat()).join()).toContain("⌖");
});
