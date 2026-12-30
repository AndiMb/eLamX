import { createStore } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { defaultReportTemplate, SECTION_KINDS } from "../lib/report/model";

vi.hoisted(() => vi.stubGlobal("window", { localStorage, addEventListener: () => {}, removeEventListener: () => {} }));

/** A template as it was before there were checks and tests in a report. */
const OLD = { name: "Alt", laminates: [], loadCases: "all", detail: "results", paper: "a4", author: "", signature: false, sections: ["laminate", "buckling"] };

async function start() {
  vi.resetModules();
  return { atoms: await import("./reportAtoms"), store: createStore() };
}
beforeEach(() => localStorage.clear());

describe("a stored template", () => {
  it("has the parts it does not know yet, and not those ticked off", async () => {
    localStorage.setItem("elamx.reportDraft", JSON.stringify(OLD));
    localStorage.setItem("elamx.reportTemplates", JSON.stringify([OLD]));
    const { atoms, store } = await start();
    const sections = ["laminate", "buckling", "proofs", "testEvaluation"];
    expect(store.get(atoms.reportDraftAtom).sections).toEqual(sections);
    expect(store.get(atoms.reportTemplatesAtom)[0].sections).toEqual(sections);
    const { load_cases, loadCases: _, ...file } = { ...OLD, load_cases: "all" as const } as never as Record<string, unknown>;
    expect(atoms.fromFileTemplate({ ...file, load_cases } as never).sections).toEqual(sections);
  });

  it("keeps a new part ticked off once somebody did", async () => {
    const { atoms, store } = await start();
    const draft = { ...defaultReportTemplate(), sections: ["laminate" as const] };
    store.set(atoms.reportDraftAtom, draft);
    expect(atoms.fromFileTemplate(atoms.toFileTemplate(draft))).toEqual(draft);
    const again = await start();
    expect(again.store.get(again.atoms.reportDraftAtom)).toEqual(draft);
  });

  it("starts with everything but what is chosen for a question", async () => {
    const { atoms, store } = await start();
    expect(store.get(atoms.reportDraftAtom).sections).toEqual(SECTION_KINDS.filter((k) => k !== "comparison" && k !== "studies"));
  });
});
