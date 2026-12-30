// Near the limit: a check that fails must not stand beside a number that
// reads as if it held, and a load factor below 1 is not "1".
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import { translate } from "../../i18n";
import { defaultBucklingInput } from "../../store/bucklingAtoms";
import { defaultDeformationInput } from "../../store/deformationAtoms";
import { loadCasesOf } from "../../store/laminateAtoms";
import { toDisplayTable } from "../export/table";
import type { FailureMetric } from "../failureMetric";
import { importProject } from "../projectFile";
import { elamx } from "../wasm";
import { buildReport } from "./build";
import { collectResults, type CollectedResults } from "./collect";
import { defaultFormats } from "./context";
import { defaultReportTemplate, type Block, type ReportTemplate } from "./model";

const example = (name: string) =>
  importProject(readFileSync(fileURLToPath(new URL(`../../../../elamx-core/core/tests/golden/java/${name}example1.elamx`, import.meta.url)), "utf8"));
type Project = Awaited<ReturnType<typeof example>>;

const NEAR = 0.999996;

async function reportOf(project: Project, sections: ReportTemplate["sections"], metric: FailureMetric = "rf") {
  const template = { ...defaultReportTemplate(), sections };
  const collected = await collectResults(template, project, elamx, () => undefined);
  const blocks = buildReport(
    template,
    collected,
    { t: (key, params) => translate("en", key, params), locale: "en", formats: defaultFormats, metric, detail: "derivation" },
    { projectName: "", author: "", date: new Date(0), version: "" },
  ).sections.flatMap((s) => s.blocks);
  return { collected, blocks };
}
const rows = (blocks: Block[]) => blocks.flatMap((b) => (b.t === "keyValue" ? b.rows : []));
const cells = (blocks: Block[]) =>
  blocks.flatMap((b) => (b.t === "table" ? toDisplayTable(b.table, { locale: "en", formats: defaultFormats }).rows : []));

async function plate(): Promise<Project> {
  const project = await example("notch");
  return { ...project, cutouts: {}, laminates: [{ ...project.laminates[0], carryOver: {} }] };
}

it.each([["rf"], ["irf"], ["mos"]] as const)("a ply that fails by a hair says so in %s, table and verdict", async (metric) => {
  const project = await plate();
  const under = (n: number): Project => ({
    ...project,
    laminates: project.laminates.map((l) => ({ ...l, loadCases: [{ ...loadCasesOf(l)[0], dofValues: [n, 0, 0, 0, 0, 0], useStrain: Array(6).fill(false) }] })),
  });
  const smallest = (c: CollectedResults) =>
    Math.min(...c.laminates[0].cases[0].clt!.layer_results.flatMap((l) => [l.rr_lower, l.rr_upper].map((r) => r.minimal_reserve_factor)));
  const first = smallest((await reportOf(under(100), ["layerResults"])).collected);
  const { blocks } = await reportOf(under((100 * first) / NEAR), ["layerResults", "comparison"], metric);
  const failing = cells(blocks).filter((r) => r.includes(translate("en", "layerResults.failed")));
  expect(failing.length).toBeGreaterThan(0);
  const limit = metric === "mos" ? 0 : 1;
  for (const row of failing) {
    // The metric's cells are the ones with a fraction.
    const shown = row.filter((c) => /^-?\d+\.\d|^-?\d\.\d+E/.test(c)).map(Number);
    expect(shown.some((v) => (metric === "irf" ? v > limit : v < limit)), row.join(" | ")).toBe(true);
  }
});

it("the single values of a proof show a failing reserve as failing", async () => {
  const project = await example("bondedjoint");
  const reserves = (blocks: Block[]) => cells(blocks).filter((r) => r[1] === "RF").map((r) => Number(r[2]));
  const before = await reportOf(project, ["proofs"]);
  const proof = before.collected.laminates.flatMap((l) => l.proofs).find((p) => p.proof === "bondedJoint")!;
  if (proof.proof !== "bondedJoint" || "error" in proof.answer) throw new Error("no result");
  // With all its digits, as the core returns one.
  for (const q of proof.answer.quantities) if (q.id.endsWith("rf_shear")) q.values = [0.99999612345678];
  const template = { ...defaultReportTemplate(), sections: ["proofs"] as ReportTemplate["sections"] };
  const { sections } = buildReport(
    template,
    before.collected,
    { t: (key, params) => translate("en", key, params), locale: "en", formats: defaultFormats, metric: "rf", detail: "results" },
    { projectName: "", author: "", date: new Date(0), version: "" },
  );
  const shown = reserves(sections.flatMap((s) => s.blocks));
  expect(shown.some((v) => v < 1 && v > 0.9999)).toBe(true);
  expect(shown).not.toContain(1);
});

it("a plate that buckles just below its load has no load factor of 1", async () => {
  const project = await plate();
  const [{ id }] = project.laminates;
  const input = (n_x: number) => ({ ...defaultBucklingInput(), n_x, n_y: 0, n_xy: 0 });
  const at = (n: number) => reportOf({ ...project, bucklings: { [id]: input(n) } }, ["buckling"]);
  const outcome = (await at(-100)).collected.laminates[0].buckling[0].outcome;
  if ("error" in outcome) throw new Error(outcome.error);
  const load = (-100 * outcome.result.critical_factor!) / NEAR;
  const { blocks } = await at(load);
  const said = [
    ...rows(blocks).map(([, value]) => value),
    ...cells(blocks).map((r) => r[1]),
    ...blocks.flatMap((b) => (b.t === "figure" ? [b.caption] : b.t === "formula" ? [b.substituted ?? ""] : [])),
  ];
  expect(said.filter((s) => s.includes("0.999996")).length, said.join("\n")).toBe(4);
  expect(said).not.toContain("1");
});

it("a deflection over its limit is not written as the limit", async () => {
  const project = await plate();
  const [{ id }] = project.laminates;
  const base = defaultDeformationInput();
  const input = { ...base, loads: base.loads.map((l) => ({ ...l, force: 0.001 })) };
  const at = (limit: number) => reportOf({ ...project, deformations: { [id]: { ...input, max_displacement_z: limit } } }, ["deformation"]);
  const outcome = (await at(0)).collected.laminates[0].deformation[0].outcome;
  if ("error" in outcome) throw new Error(outcome.error);
  const size = Math.abs(outcome.result.max_deflection);
  // The limit a user types, a hair below what comes out.
  const limit = Number((size * NEAR).toPrecision(7));
  const shown = rows((await at(limit)).blocks);
  const max = shown.find(([label]) => label === translate("en", "report.deformation.max"))![1];
  expect(Math.abs(parseFloat(max)), max).toBeGreaterThan(limit);
});
