// A load case without a load has no governing ply, and the report names none.
import { expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { translate } from "../../i18n";
import { importProject } from "../projectFile";
import { elamx } from "../wasm";
import { buildReport } from "./build";
import { collectResults } from "./collect";
import { defaultFormats } from "./context";
import { defaultReportTemplate, SECTION_KINDS } from "./model";
it("names no governing ply without a load", async () => {
  const project = await importProject(readFileSync(fileURLToPath(new URL("../../../../elamx-core/core/tests/golden/java/strengthexample1.elamx", import.meta.url)), "utf8"));
  for (const { loadCases } of project.laminates) {
    for (const c of loadCases) Object.assign(c, { dofValues: [0, 0, 0, 0, 0, 0], deltaT: 0, deltaH: 0, transverse: undefined });
  }
  project.comparison = project.laminates.flatMap(({ id, loadCases }) => loadCases.slice(0, 1).map((c) => ({ laminateId: id, loadCaseId: c.id })));
  const detail = "derivation";
  const sections = SECTION_KINDS.filter((kind) => kind !== "proofs");
  const template = { ...defaultReportTemplate(), sections, laminates: project.laminates.map((l) => l.id), loadCases: "all" as const, detail } as const;
  const collected = await collectResults(template, project, elamx, () => undefined);
  const ctx = { t: (k: never, p: never) => translate("de", k, p), locale: "de", formats: defaultFormats, metric: "rf", detail };
  const doc = buildReport(template, collected, ctx as never, { projectName: "", author: "", date: new Date(0), version: "" });
  const blocks = doc.sections.flatMap((s) => s.blocks);
  expect(blocks.flatMap((b) => (b.t === "keyValue" ? b.rows.map(([key]) => key) : [])).filter((key) => key.startsWith("Maßgebende"))).toEqual([]);
  const last = (title: string) => blocks.flatMap((b) => (b.t === "table" && b.table.title === title ? b.table.rows.map((row) => row.at(-1)) : []));
  expect(new Set(last("Übersicht der Reservefaktoren"))).toEqual(new Set([null]));
  expect(new Set(last("Vergleich"))).toEqual(new Set([null]));
});
