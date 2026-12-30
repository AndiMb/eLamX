// Every check a page makes has to be in the report, with the same answer.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { translate } from "../../i18n";
import type { LaminateConfig } from "../../store/laminateAtoms";
import { importProject } from "../projectFile";
import { elamx } from "../wasm";
import { buildReport } from "./build";
import { calculationsOf, collectResults, reportedCalculations } from "./collect";
import { defaultFormats } from "./context";
import { defaultReportTemplate, type Block, type ReportTemplate } from "./model";

const example = (name: string) =>
  importProject(readFileSync(fileURLToPath(new URL(`../../../../elamx-core/core/tests/golden/java/${name}example1.elamx`, import.meta.url)), "utf8"));

type Project = Awaited<ReturnType<typeof example>>;

async function report(project: Project, change: Partial<ReportTemplate> = {}, locale: "de" | "en" = "de", without: string[] = []) {
  const template = { ...defaultReportTemplate(), ...change };
  const collected = await collectResults(template, project, elamx, () => undefined, { without });
  const doc = buildReport(
    template,
    collected,
    { t: (key, params) => translate(locale, key, params), locale, formats: defaultFormats, metric: "rf", detail: "results" },
    { projectName: "", author: "", date: new Date(0), version: "" },
  );
  return { collected, doc, blocks: doc.sections.flatMap((s) => s.blocks) };
}

/** The blocks under a heading, up to the next one. */
function under(blocks: Block[], heading: string): Block[] {
  const from = blocks.findIndex((b) => b.t === "heading" && b.text === heading);
  expect(from, `${heading} in ${blocks.flatMap((b) => (b.t === "heading" ? [b.text] : [])).join(" | ")}`).toBeGreaterThanOrEqual(0);
  const rest = blocks.slice(from + 1);
  const end = rest.findIndex((b) => b.t === "heading");
  return end < 0 ? rest : rest.slice(0, end);
}
const rowsOf = (blocks: Block[]) => Object.fromEntries(blocks.flatMap((b) => (b.t === "keyValue" ? b.rows : [])));
const textOf = (blocks: Block[]) => blocks.flatMap((b) => (b.t === "paragraph" ? [b.text] : [])).join("\n");

const only = { sections: ["proofs", "testEvaluation"] as ReportTemplate["sections"] };

describe("the checks in the report", () => {
  it("has the bolted joints, each with its smallest reserve factor and its place", async () => {
    const { blocks, collected } = await report(await example("boltedjoint"), only);
    const part = under(blocks, "Bolzenverbindung: Two bolts to strap, single shear");
    const proof = collected.laminates.flatMap((l) => l.proofs).find((p) => p.name.startsWith("Two bolts"))!;
    if (proof.proof !== "boltedJoint" || "error" in proof.answer) throw new Error("no result");
    const { reserve_factor, bolt } = proof.answer.result.critical!;
    const rows = rowsOf(part);
    expect(rows["Nachweis"]).toBe(reserve_factor < 1 ? "nicht erfüllt" : "erfüllt");
    expect(rows["Maßgebender RF"]).toContain(reserve_factor.toFixed(3).replace(".", ","));
    expect(rows["Maßgebender RF"]).toContain(`Bolzen ${bolt}`);
    expect(rows["Zweites Teil"]).toBeTruthy();
    expect(part.some((b) => b.t === "table" && b.table.rows.some((r) => r[0] === "Durchmesser" && r[2] === "4,8"))).toBe(true);
  });

  it.each([
    ["bondedjoint", "Klebverbindung: Double lap", "nicht erfüllt", "0,881"],
    ["profile", "Profil: I section in compression", "erfüllt", "3,398 (Örtliches Beulen, Steg)"],
    ["notch", "Kerbfestigkeit: Point stress, tension", "erfüllt", "1,797"],
    ["strength", "Eckenaufreißen: Opening moment", "erfüllt", "3,101"],
    ["tube", "Rohr: Compression, bending, torsion", "nicht erfüllt", "0,791 (Beulen)"],
  ])("has those of the %s example", async (name, heading, verdict, reserve) => {
    const { blocks } = await report(await example(name), only);
    const title = blocks.flatMap((b) => (b.t === "heading" && b.text.startsWith(heading) ? [b.text] : []))[0];
    const rows = rowsOf(under(blocks, title ?? heading));
    expect(rows["Nachweis"]).toMatch(new RegExp(`^${verdict}`));
    expect(rows["Maßgebender RF"]).toContain(reserve);
  });

  it("does not call a closing corner checked", async () => {
    const { blocks } = await report(await example("strength"), only);
    const part = under(blocks, "Eckenaufreißen: Closing moment");
    expect(rowsOf(part)).toEqual({});
    expect(textOf(part)).toContain("schließt");
  });

  it("has the project's tests", async () => {
    const { doc } = await report(await example("coupon"), only, "en");
    const tests = doc.sections.find((s) => s.id === "testEvaluation")!;
    expect(tests.title).toBe("Test evaluation");
    expect(tests.blocks.some((b) => b.t === "table" && b.table.rows.some((r) => r[0] === "B-basis" || /B/.test(String(r[0]))))).toBe(true);
  });

  it("leaves no calculation out without saying so", async () => {
    for (const name of ["boltedjoint", "bondedjoint", "profile", "notch", "strength", "tube"]) {
      const project = await example(name);
      for (const sections of [defaultReportTemplate().sections, defaultReportTemplate().sections.filter((s) => s !== "proofs")]) {
        const { blocks, collected } = await report(project, { sections });
        for (const [i, config] of project.laminates.entries()) {
          const shown = reportedCalculations(project, config, sections).map((c) => c.key);
          const named = collected.laminates[i].notCovered.map((c) => c.key);
          expect(new Set([...shown, ...named])).toEqual(new Set(calculationsOf(project, config).map((c) => c.key)));
          if (named.length > 0) expect(textOf(blocks)).toContain("Nicht im Bericht enthalten");
        }
      }
    }
  });

  it("says what is missing instead of failing", async () => {
    const project = await example("boltedjoint");
    const [laminate] = project.laminates.filter((l) => l.analyses?.boltedJoint);
    const [entry] = laminate.analyses!.boltedJoint;
    const change = (input: object) => ({ ...project, laminates: [{ ...laminate, analyses: { boltedJoint: [{ name: "", input: { ...(entry.input as object), ...input } }] } }] });
    const { blocks: noLoad } = await report(change({ load: null }), only);
    expect(textOf(under(noLoad, "Bolzenverbindung"))).toMatch(/Eingaben unvollständig.*Last/);
    const { blocks: noStrength } = await report(change({ allow_tension: null, allow_bearing: null, allow_shearout: null, allow_bolt_shear: null }), only);
    expect(rowsOf(under(noStrength, "Bolzenverbindung"))["Nachweis"]).toBe("nicht vollständig nachgewiesen (Festigkeiten fehlen)");
  });

  it("says when a profile has no load", async () => {
    const project = await example("profile");
    const [laminate] = project.laminates.filter((l) => l.analyses?.profile);
    const [entry] = laminate.analyses!.profile;
    const other: LaminateConfig["analyses"] = {};
    const input = { ...(entry.input as object), force_n: 0, moment_y: 0, moment_z: 0, torque: 0 };
    const { blocks } = await report({ ...project, laminates: project.laminates.map((l) => (l === laminate ? { ...l, analyses: { profile: [{ name: "", input }] } } : { ...l, analyses: other })) }, only);
    expect(rowsOf(under(blocks, "Profil"))["Nachweis"]).toBe("kein Nachweis, die Last fehlt");
  });

  it("leaves out what was ticked off, and names the rest by number", async () => {
    const project = await example("boltedjoint");
    const keys = project.laminates.flatMap((l) => reportedCalculations(project, l, ["proofs"]).map((c) => c.key));
    expect(keys.length).toBeGreaterThan(1);
    const { collected } = await report(project, only, "de", [keys[0]]);
    expect(collected.laminates.flatMap((l) => l.proofs)).toHaveLength(keys.length - 1);
  });
});
