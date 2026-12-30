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
import { defaultCutoutInput } from "../../store/cutoutAtoms";
import { defaultPressureVesselInput } from "../../store/pressureVesselAtoms";
import { defaultReportTemplate, SECTION_KINDS, type Block, type ReportTemplate } from "./model";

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

  it("has the edge of a cutout, with and without its notched strength", async () => {
    const project = await example("notch");
    const [{ id }] = project.laminates;
    const { notch, ...plain } = project.cutouts[id];
    expect(notch).toBeDefined();
    const alone = { ...project, laminates: project.laminates.slice(0, 1).map((l) => ({ ...l, carryOver: {} })), cutouts: { [id]: plain } };
    const { blocks, collected } = await report(alone, only);
    const part = under(blocks, "Ausschnitt");
    const rows = rowsOf(part);
    expect(rows["Größte Randlast"]).toBe("nα = 900 N/mm bei 90°");
    expect(rows["Lasten"]).toBe("nₓ = 300 N/mm");
    expect(rows["Durchmesser a"]).toMatch(/^6,35/);
    const table = part.flatMap((b) => (b.t === "table" ? [b.table] : []))[0];
    expect(table.rows[0]).toEqual(["nα [N/mm]", "−300", "0°", "900", "90°"].map((v) => (v === "−300" ? expect.stringMatching(/^[-−]300$/) : v)));
    expect(table.rows.map((r) => r[0])).not.toContain("mα [N]");
    expect(textOf(part)).toContain("Nicht geprüft");
    expect(collected.laminates[0].notCovered).toEqual([]);
    const { blocks: both } = await report({ ...alone, cutouts: { [id]: { ...plain, notch } } }, only);
    under(both, "Ausschnitt");
    under(both, "Kerbfestigkeit");
    const { blocks: idle } = await report({ ...alone, cutouts: { [id]: { ...defaultCutoutInput(), n_x: 0 } } }, only);
    expect(rowsOf(under(idle, "Ausschnitt"))["Größte Randlast"]).toBe("keine, die Last fehlt");
  });

  it("has the strength of a vessel, as its page has it", async () => {
    const project = await example("notch");
    const [{ id }] = project.laminates;
    const vessel = (pressure: number): Project => ({
      ...project,
      laminates: project.laminates.slice(0, 1).map((l) => ({ ...l, carryOver: {} })),
      cutouts: {},
      pressureVessels: { [id]: { ...defaultPressureVesselInput(), pressure, radius: 100, radius_type: "Mean" } },
    });
    const { blocks, collected } = await report(vessel(1), only);
    const [proof] = collected.laminates[0].proofs;
    if (proof.proof !== "vessel" || !proof.wall || !("rf" in proof.wall.verdict)) throw new Error("no verdict");
    const reserve = proof.wall.verdict.rf.minimal_reserve_factor;
    const part = under(blocks, "Drucktank");
    const rows = rowsOf(part);
    expect(rows["Nachweis"]).toBe(reserve < 1 ? "nicht erfüllt" : "erfüllt");
    expect(rows["Maßgebender RF"]).toContain(reserve.toFixed(3).replace(".", ","));
    expect(rows["Maßgebender RF"]).toContain("Lage ");
    expect(rows["nᵧ (Umfang)"] ?? rows[Object.keys(rows).find((k) => k.startsWith("nᵧ"))!]).toBe("100 N/mm");
    expect(part.some((b) => b.t === "table" && b.table.rows.length === proof.wall!.layers.length)).toBe(true);
    const { blocks: high } = await report(vessel(1000), only);
    expect(rowsOf(under(high, "Drucktank"))["Nachweis"]).toBe("nicht erfüllt");
    const { blocks: none } = await report(vessel(0), only);
    expect(rowsOf(under(none, "Drucktank"))["Nachweis"]).toBe("kein Nachweis, die Last fehlt");
    const bare = vessel(1);
    const { blocks: unknown } = await report({ ...bare, materials: bare.materials.map((m) => ({ ...m, r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 })) }, only);
    expect(rowsOf(under(unknown, "Drucktank"))["Nachweis"]).toMatch(/^nicht vollständig nachgewiesen \(Festigkeitswerte fehlen/);
    // Also with every load case ticked off.
    const { blocks: noCase } = await report(vessel(1), only, "de", project.laminates[0].loadCases.map((c) => `${id}|clt|${c.id}`));
    expect(rowsOf(under(noCase, "Drucktank"))["Maßgebender RF"]).toBe(rows["Maßgebender RF"]);
  });

  it("has the angle of a corner beside its check, and says why there is none", async () => {
    const project = await example("strength");
    const { blocks } = await report(project, only);
    const title = blocks.flatMap((b) => (b.t === "heading" && /^Spring-In.*Opening moment/.test(b.text) ? [b.text] : []))[0];
    const rows = rowsOf(under(blocks, title ?? "Spring-In: Opening moment"));
    expect(rows["Winkeländerung"]).toBe("Winkel schließt sich um 0,4243°");
    expect(rows["Innenwinkel am Bauteil"]).toBe("89,576°");
    const skew = { ...project, laminates: project.laminates.map((l) => ({ ...l, symmetric: false, layers: l.layers.map((ply, i) => ({ ...ply, angle: i * 20 })) })) };
    const { blocks: none } = await report(skew, only);
    expect(textOf(under(none, title))).toBe("Nicht berechenbar: Nur für symmetrische Laminate");
  });

  it("keeps the two results of a calculation together", async () => {
    const { collected } = await report(await example("notch"), only);
    const own = collected.laminates[0].proofs.map((p) => `${p.proof} ${p.name}`);
    expect(own.slice(0, 2)).toEqual(["cutout Point stress, tension", "notch Point stress, tension"]);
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
      const all = defaultReportTemplate().sections;
      for (const sections of [all, ...SECTION_KINDS.map((left) => all.filter((s) => s !== left)), ["materials" as const]]) {
        const { doc, collected } = await report(project, { sections });
        for (const [i, config] of project.laminates.entries()) {
          const shown = reportedCalculations(project, config, sections).map((c) => c.key);
          const named = collected.laminates[i].notCovered.map((c) => c.key);
          expect([...shown, ...named].sort()).toEqual(calculationsOf(project, config).map((c) => c.key).sort());
          if (sections === all) expect(named).toEqual([]);
          const own = doc.sections.find((s) => s.id === `laminate:${config.id}`)?.blocks ?? [];
          expect(textOf(own).includes("Nicht im Bericht enthalten")).toBe(named.length > 0);
        }
      }
    }
  });

  it("names the project's own calculations that are not in it", async () => {
    const project = await example("coupon");
    const { doc } = await report(project, { sections: ["laminate"] });
    const others = doc.sections.find((s) => s.id === "others")!;
    expect(others.title).toBe("Weitere Berechnungen");
    expect(textOf(others.blocks)).toMatch(/^Nicht im Bericht enthalten: Versuchsauswertung/);
    const { doc: whole } = await report(project);
    expect(whole.sections.some((s) => s.id === "others")).toBe(false);
    const { doc: sandwich } = await report({ ...project, analyses: { ...project.analyses, sandwich: [{ name: "Deck", input: {} }] } });
    expect(textOf(sandwich.sections.find((s) => s.id === "others")!.blocks)).toContain(": Deck.");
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
    expect(collected.laminates.flatMap((l) => l.notCovered.map((c) => c.key))).toEqual([keys[0]]);
  });
});
