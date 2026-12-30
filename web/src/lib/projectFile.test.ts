import { defaultSweep, defaultVariation, type StudyDef } from "./study/model";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { createStore } from "jotai";
import { translate } from "../i18n";
import { exportProject, importProject, isNewerFile, needsNewerElamx } from "./projectFile";
import { projectAnalysesAtom } from "../store/analysisAtoms";
import { drapingKind, drapingVariant } from "../store/analyses/draping";
import type { NamedSandwich } from "./generated/NamedSandwich";
import {
  loadProjectAtom, newProjectAtom, projectSnapshotAtom, projectSnapshotV2Atom, restoreProjectAtom,
} from "../store/projectAtoms";

// The golden reference file, read through this app and written back out.
//
// The Rust side already checks that the file survives its own reader and
// writer. What it cannot check is the step in between: this app takes the
// project apart into atoms and puts it back together, and anything it does not
// carry is gone by the time the core writes. The `<optimizations>` section is
// the one that most needs saying so - the desktop program's batch mode does
// not read it back, so a mistake there would not show up anywhere else.
const REFERENCE = readFileSync(
  fileURLToPath(new URL("../../../elamx-core/core/tests/golden/reference.elamx", import.meta.url)),
  "utf8",
);

/** Written by eLamX 3.3.0: every module and every optional field. */
const ALL_FIELDS = readFileSync(
  fileURLToPath(
    new URL("../../../elamx-core/core/tests/golden/java/all_fields_java.elamx", import.meta.url),
  ),
  "utf8",
);

/** The original's own example of the reduced input format. */
const REDUCED = readFileSync(
  fileURLToPath(new URL("../../../elamx-core/core/tests/golden/reduced.elamxb", import.meta.url)),
  "utf8",
);

function section(xml: string, tag: string): string {
  const start = xml.indexOf(`<${tag}>`);
  const end = xml.indexOf(`</${tag}>`, start);
  expect(start, `<${tag}> fehlt`).toBeGreaterThanOrEqual(0);
  return xml.slice(start, end + tag.length + 3);
}

describe("ein Projekt durch die App und zurück", () => {
  it("gibt die Optimierungen unverändert wieder aus", async () => {
    const snapshot = await importProject(REFERENCE);

    // One is shown in the module, the rest are carried.
    expect(snapshot.optimization?.name).toBe("GM-Opt-SDA");
    expect(snapshot.extraOptimizations).toHaveLength(3);

    const written = await exportProject(snapshot);
    expect(section(written, "optimizations")).toBe(section(REFERENCE, "optimizations"));
  });

  /// Attributes and elements the core does not know travel through the app's
  /// own shape, in which the analyses are taken apart field by field.
  it("behält unbekannte Angaben in allem, was es auseinandernimmt", async () => {
    const tags = [
      "elamx", "laminates", "laminate", "layer", "material", "fibre", "matrix", "calculation",
      "buckling", "lastplyfailure", "pressurevessel", "deformation", "vibration", "springIn",
      "cutout", "optimization", "Stiffener", "minimalReserverFactorCalculator",
    ];
    let source = ALL_FIELDS;
    for (const tag of tags) {
      source = source
        .replace(new RegExp(`<${tag}(?=[ >])`, "g"), `<${tag} erfunden="${tag}"`)
        .replace(new RegExp(`</${tag}>`, "g"), `<neu_${tag}>1</neu_${tag}></${tag}>`);
    }
    const written = await exportProject(await importProject(source));
    for (const tag of tags) {
      const count = (xml: string, text: string) => xml.split(text).length;
      for (const text of [`erfunden="${tag}"`, `<neu_${tag}>1</neu_${tag}>`]) {
        expect(count(source, text), text).toBeGreaterThan(1);
        expect(count(written, text), text).toBe(count(source, text));
      }
    }
  });

  /// A `.elamxb` opens as an ordinary project, which is the whole claim: the
  /// shorthand is for writing the question, not for holding the answer.
  it("öffnet auch die reduzierte Eingabedatei", async () => {
    const snapshot = await importProject(REDUCED, "reduced");

    // Three laminates from two in the file: the degraded twin the reader
    // invents for the buckling analyses is the third.
    expect(snapshot.laminates.map((l) => l.name)).toEqual([
      "Laminate HSB 37103-01",
      "Laminate HSB 37103-01 Buckling",
      "Beispiellaminat",
    ]);
    // A layer with no thickness of its own took the material's.
    expect(snapshot.laminates[0].layers[0].thickness).toBe(0.125);
    // The load cases became real load cases, by name.
    expect(snapshot.laminates[0].loadCases.map((c) => c.name)).toEqual([
      "Calculation A1",
      "Calculation A2",
    ]);
    // And it saves as an ordinary project.
    const written = await exportProject(snapshot);
    expect(written).toContain("<laminate ");
    expect(written).toContain("Laminate HSB 37103-01 Buckling");
  });
});

// `<webExtension>`: what only this app keeps in a project.
describe("die Web-Erweiterung der Projektdatei", () => {
  /// A project that uses nothing web-only must come out exactly as the desktop
  /// would write it - otherwise every desktop file opened and saved here would
  /// carry a diff for nothing.
  it("schreibt keine Erweiterung, solange nichts drinsteht", async () => {
    const snapshot = await importProject(REFERENCE);
    expect(snapshot.comparison).toEqual([]);
    const written = await exportProject(snapshot);
    expect(written).not.toContain("webExtension");
  });

  it("ergänzt fehlende Kriterienwerte wie eLamX und sagt es einmal", async () => {
    const opened = await importProject(REFERENCE);
    expect(opened.materials[0].additional_values["rotem.em"]).toBe(4500);
    expect(opened.importNotices![0]).toEqual({
      kind: "missing_parameters",
      materials: ["GM-CFK-UD", "GM-GFK-UD", "GM-Alu"],
      criteria: ["rotem"],
    });
    expect((await importProject(await exportProject(opened))).importNotices).toEqual([]);
  });

  it("nimmt den Vergleich in die Datei mit und bringt ihn zurück", async () => {
    const opened = await importProject(REFERENCE);
    const [first, second] = opened.laminates;
    const comparison = [
      { laminateId: first.id, loadCaseId: first.loadCases[1].id },
      { laminateId: second.id, loadCaseId: second.loadCases[0].id },
    ];

    const written = await exportProject({ ...opened, comparison });
    expect(written).toContain('<webExtension schema="1">');
    const reopened = await importProject(written);

    // Load cases get fresh ids on every open, so what has to survive is which
    // laminate and which of its load cases each column shows.
    const named = (s: typeof reopened) =>
      s.comparison.map((v) => {
        const laminate = s.laminates.find((l) => l.id === v.laminateId)!;
        return [laminate.name, laminate.loadCases.find((c) => c.id === v.loadCaseId)!.name];
      });
    expect(named(reopened)).toEqual(named({ ...opened, comparison }));
    expect(reopened.importNotices).toEqual([]);
  });

  /// A load case renamed or reordered in eLamX 3.x: the position no longer
  /// matches, the name still finds it.
  it("findet eine Vergleichsspalte über den Namen, wenn die Position nicht mehr stimmt", async () => {
    const opened = await importProject(REFERENCE);
    const laminate = opened.laminates[0];
    const target = laminate.loadCases[2];
    const written = await exportProject({
      ...opened,
      comparison: [{ laminateId: laminate.id, loadCaseId: target.id }],
    });
    // What an edit in the desktop amounts to: the first load case is gone.
    const edited = written.replace(/<calculation name="[^"]*">[\s\S]*?<\/calculation>/, "");
    const reopened = await importProject(edited);
    const column = reopened.comparison[0];
    expect(
      reopened.laminates[0].loadCases.find((c) => c.id === column.loadCaseId)?.name,
    ).toBe(target.name);
  });

  it("meldet eine Vergleichsspalte, die es nicht mehr gibt, statt sie still zu verlieren", async () => {
    const opened = await importProject(REFERENCE);
    const laminate = opened.laminates[0];
    const written = await exportProject({
      ...opened,
      comparison: [{ laminateId: laminate.id, loadCaseId: laminate.loadCases[0].id }],
    });
    const renamed = written.replaceAll(
      `"load_case_name":"${laminate.loadCases[0].name}"`,
      '"load_case_name":"Gibt es nicht"',
    );
    const reopened = await importProject(renamed);
    expect(reopened.comparison).toEqual([]);
    expect(reopened.importNotices).toEqual([
      { kind: "comparison_variant_dropped", laminate: laminate.name, loadCase: "Gibt es nicht" },
    ]);
  });

  /// Studies are project objects (E8): their definitions travel with the
  /// file, load cases named by position and name since their ids do not.
  it("schreibt Studien in die Datei und liest sie zurück", async () => {
    const opened = await importProject(REFERENCE);
    const [first, second] = opened.laminates;
    const studies: StudyDef[] = [
      {
        id: "m1",
        name: "Matrix ]]> <laminate>",
        kind: "matrix",
        matrix: {
          laminates: [first.id, second.id],
          columns: "load_case",
          loadCases: [
            { laminateId: first.id, loadCaseId: first.loadCases[1].id },
            { laminateId: second.id, loadCaseId: second.loadCases[0].id },
          ],
          criteria: [],
          output: "lpf",
          transpose: true,
        },
      },
      {
        id: "s1",
        name: "Winkel",
        kind: "sweep",
        sweep: {
          laminateId: first.id,
          loadCaseId: first.loadCases[2].id,
          x: { ...defaultVariation("angle"), layers: [first.layers[0].id], negated: [first.layers[1].id] },
          y: { ...defaultVariation("plate"), dim: "b" },
          outputs: ["min_rf", "buckling_factor", "ex"],
          plies: 24,
          fractions: [0.4, 0.4, 0.2],
        },
      },
    ];
    const xml = await exportProject({ ...opened, studies });
    const reopened = await importProject(xml);
    // The same definitions, with the load cases found again by position.
    const byName = (snapshot: typeof reopened, laminateId: string, loadCaseId: string | null) =>
      snapshot.laminates.find((l) => l.id === laminateId)!.loadCases.find((c) => c.id === loadCaseId)?.name;
    const [matrix, sweep] = reopened.studies!;
    expect(matrix.kind).toBe("matrix");
    expect(sweep.kind).toBe("sweep");
    if (matrix.kind !== "matrix" || sweep.kind !== "sweep") return;
    expect({ ...matrix.matrix, loadCases: [] }).toEqual({ ...studies[0].kind === "matrix" ? studies[0].matrix : {}, loadCases: [] });
    expect(matrix.matrix.loadCases.map((s) => byName(reopened, s.laminateId, s.loadCaseId))).toEqual([
      first.loadCases[1].name,
      second.loadCases[0].name,
    ]);
    expect(byName(reopened, sweep.sweep.laminateId, sweep.sweep.loadCaseId)).toBe(first.loadCases[2].name);
    expect({ ...sweep.sweep, loadCaseId: null }).toEqual({ ...(studies[1].kind === "sweep" ? studies[1].sweep : {}), loadCaseId: null });
    expect(reopened.importNotices).toEqual([]);
    // And stable: saving what was read writes the same file.
    expect(await exportProject(reopened)).toBe(xml);
  });

  /// eLamX's own file: what it wrote has to come through the app's state, also
  /// the item nobody here can read.
  it("trägt Sandwiches und Drapierungen durch die App und zurück", async () => {
    const java = readFileSync(
      fileURLToPath(new URL("../../../elamx-core/core/tests/golden/modules/sandwich.elamx", import.meta.url)),
      "utf8",
    );
    const later = '<sandwich name="später"><structure>SHELL</structure></sandwich>';
    const opened = await importProject(java.replace("</sandwich>", "<glue>0.2</glue></sandwich>").replace("</sandwiches>", `${later}</sandwiches>`));
    const read = opened.analyses!.sandwich as NamedSandwich[];
    expect(read.map((s) => s.name)).toEqual(['Prüfkörper <1> & "2"', "leer"]);
    expect(read[0].input.values.structure).toBe("bending");
    expect(read[0].unknown?.elements).toHaveLength(1);
    expect(opened.importNotices).toContainEqual({ kind: "unreadable_sandwich", name: "später", field: "structure" });

    const store = createStore();
    store.set(loadProjectAtom, opened);
    const before = store.get(projectSnapshotV2Atom);
    store.set(projectAnalysesAtom, {});
    const input = { ...drapingKind.defaultInput!(), compare: true, kept: [drapingVariant("dome", [100, 25, 70, 40])], locking_angle: 35 };
    const draping = [{ name: "Kuppel", input }];
    store.set(restoreProjectAtom, { ...before, analyses: { ...before.analyses, draping } });

    const xml = await exportProject(store.get(projectSnapshotAtom));
    expect(xml).toContain(later);
    expect(xml).toMatch(/<glue>0\.2<\/glue>/);
    const again = await importProject(xml);
    expect(again.analyses).toEqual({ sandwich: read, draping });
    // The next project starts without them
    store.set(newProjectAtom);
    const empty = store.get(projectSnapshotAtom);
    expect([empty.analyses, empty.unsupportedSandwiches]).toEqual([{}, []]);
  });

  /// A study of a later version - a kind this build does not know - is kept
  /// as it was read and written back unchanged.
  it("trägt eine Studie unbekannter Art unverändert weiter", async () => {
    const opened = await importProject(REFERENCE);
    const xml = await exportProject({ ...opened, studies: [] });
    const newer = xml.replace(
      "</elamx>",
      '    <webExtension schema="1"><![CDATA[{"schema":1,"studies":[{"id":"x","name":"Monte Carlo","kind":"monte_carlo"}]}]]></webExtension>\n</elamx>',
    );
    const reopened = await importProject(newer);
    expect(reopened.studies).toEqual([
      { id: "x", name: "Monte Carlo", kind: "unknown", raw: { id: "x", name: "Monte Carlo", kind: "monte_carlo" } },
    ]);
    expect(await exportProject(reopened)).toContain('"kind":"monte_carlo"');
  });

  it("meldet einen Lastfall einer Studie, den die Datei nicht mehr hat", async () => {
    const opened = await importProject(REFERENCE);
    const laminate = opened.laminates[0];
    const written = await exportProject({
      ...opened,
      studies: [
        {
          id: "s",
          name: "Studie",
          kind: "sweep",
          sweep: { ...defaultSweep(laminate.id), loadCaseId: laminate.loadCases[0].id },
        },
      ],
    });
    const renamed = written.replaceAll(`"load_case_name":"${laminate.loadCases[0].name}"`, '"load_case_name":"Weg"');
    const reopened = await importProject(renamed);
    expect(reopened.importNotices).toEqual([{ kind: "study_load_case_dropped", study: "Studie", loadCase: "Weg" }]);
    const study = reopened.studies![0];
    expect(study.kind === "sweep" && study.sweep.loadCaseId).toBeNull();
  });

  it("schreibt Report-Vorlagen in die Datei und liest sie zurück", async () => {
    const opened = await importProject(REFERENCE);
    const template = {
      name: "Prüfbericht",
      sections: ["materials", "layerResults"] as ("materials" | "layerResults")[],
      laminates: [opened.laminates[0].id],
      loadCases: "all" as const,
      detail: "derivation" as const,
      paper: "letter" as const,
      author: "A. Prüfer",
      signature: true,
    };
    const xml = await exportProject({ ...opened, reportTemplates: [template] });
    expect(xml).toContain('"load_cases":"all"');
    const reopened = await importProject(xml);
    expect(reopened.reportTemplates).toEqual([template]);
  });

  it("reicht den Hinweis des Kerns auf ein unbekanntes Schema durch", async () => {
    const newer = REFERENCE.replace(
      "</elamx>",
      '    <webExtension schema="9"><![CDATA[{"schema":9}]]></webExtension>\n</elamx>',
    );
    const opened = await importProject(newer);
    expect(opened.importNotices).toContainEqual({ kind: "unknown_web_extension_schema", schema: "9" });
    // Kept as it came.
    expect(await exportProject(opened)).toContain('<webExtension schema="9">');
  });
});

describe("Zusatzkriterien je Lage in der Datei", () => {
  /// Web -> file -> web: what the table shows comes back as it was, and what
  /// eLamX 3.x reads - each layer's own criterion - is untouched.
  it("überstehen Speichern und Öffnen", async () => {
    const opened = await importProject(REFERENCE);
    const laminate = opened.laminates[0];
    const [first, second] = laminate.layers;
    const edited = {
      ...opened,
      laminates: [
        {
          ...laminate,
          layers: laminate.layers.map((l) =>
            l.id === first.id
              ? { ...l, extraCriteria: ["tsai_wu" as const, "hashin" as const] }
              : l,
          ),
        },
        ...opened.laminates.slice(1),
      ],
    };
    const written = await exportProject(edited);
    expect(written).toContain(`"layer_uuid":"${first.id}","primary":"${first.criterionId}"`);

    const reopened = await importProject(written);
    expect(reopened.importNotices).toEqual([]);
    expect(reopened.laminates[0].layers[0].extraCriteria).toEqual(["tsai_wu", "hashin"]);
    expect(reopened.laminates[0].layers[1]).toEqual(second);
    expect(reopened.laminates[0].layers.map((l) => l.criterionId)).toEqual(
      laminate.layers.map((l) => l.criterionId),
    );
  });

  /// A change of the layer's criterion in eLamX 3.x leaves the extension in
  /// place but no longer true, so its extras go and the user is told. The first
  /// extra criterion is eLamX's own second one and stays.
  it("werden verworfen, wenn eLamX 3.x das Kriterium geändert hat", async () => {
    const opened = await importProject(REFERENCE);
    const laminate = opened.laminates[0];
    const first = laminate.layers[0];
    const written = await exportProject({
      ...opened,
      laminates: [
        { ...laminate, layers: [{ ...first, extraCriteria: ["tsai_wu", "puck"] }, ...laminate.layers.slice(1)] },
        ...opened.laminates.slice(1),
      ],
    });
    const javaEdited = written.replace(
      "<criterion>de.elamx.laminate.addFailureCriteria.MaxStress</criterion>",
      "<criterion>de.elamx.laminate.addFailureCriteria.Hoffman</criterion>",
    );
    const reopened = await importProject(javaEdited);
    expect(reopened.laminates[0].layers[0].extraCriteria).toEqual(["tsai_wu"]);
    expect(reopened.laminates[0].layers[0].criterionId).toBe("hoffman");
    expect(reopened.importNotices).toEqual([
      {
        kind: "stale_layer_criteria",
        laminate: laminate.name,
        layer: first.name,
        reason: "criterion_changed",
        extra: ["puck"],
      },
    ]);
  });
});

describe("Schwellwerte der Aufbauregeln in der Datei", () => {
  it("überstehen Speichern und Öffnen, und fehlen, wenn nie geändert", async () => {
    const opened = await importProject(REFERENCE);
    expect(opened.stackingRuleSettings).toBeNull();
    expect(await exportProject(opened)).not.toContain("stacking_rule_settings");

    const settings = { min_fraction: 0.125, max_consecutive: 3 };
    const reopened = await importProject(await exportProject({ ...opened, stackingRuleSettings: settings }));
    expect(reopened.stackingRuleSettings).toEqual(settings);
  });
});

describe("the names of calculations", () => {
  it("are the same after saving and opening, given or not", async () => {
    const opened = await importProject(REFERENCE);
    const [laminate] = opened.laminates;
    const input = Object.values(opened.deformations)[0];
    const saved = (deformationName?: string) =>
      exportProject({
        ...opened,
        laminates: [{ ...laminate, carryOver: { deformationName } }],
        deformations: { [laminate.id]: input },
      });
    const reopened = await importProject(await saved());
    // eLamX gets the name it uses itself; here the module's own stands in again.
    expect(await saved()).toContain("Plattenverformung");
    expect(reopened.laminates[0].carryOver?.deformationName).toBeUndefined();
    expect((await importProject(await saved("Eigene"))).laminates[0].carryOver?.deformationName).toBe("Eigene");
  });
});

describe("transverse forces of an optimisation", () => {
  it("come back from a file eLamX saved, and are not where it would delete them", async () => {
    const saved = readFileSync(new URL("../../../elamx-core/core/tests/golden/java/optimization_shear_3_4.elamx", import.meta.url), "utf8");
    const opened = await importProject(saved);
    expect(opened.importNotices?.filter((n) => n.kind === "stale_optimization_shear")).toEqual([]);
    const forces = opened.optimization?.input.constraints.map((c) => (c.kind === "clt" ? c.transverse : null));
    expect(forces).toEqual([undefined, { q_x: 12.5, q_y: 0 }]);
    const written = await exportProject(opened);
    expect(written).not.toContain("<q_x>");
    expect((await importProject(written)).optimization).toEqual(opened.optimization);
  });
});

describe("the version of the file", () => {
  it("is 2 only while the project holds what older versions of eLamX get wrong", async () => {
    const snapshot = await importProject(REFERENCE);
    expect(needsNewerElamx(await exportProject(snapshot))).toBe(false);
    const [layer] = snapshot.laminates[0].layers;
    layer.criterionLevel = 0.667;
    const newer = await exportProject(snapshot);
    expect(needsNewerElamx(newer)).toBe(true);
    const back = await importProject(newer);
    back.laminates[0].layers[0].criterionLevel = 1;
    expect(needsNewerElamx(await exportProject(back))).toBe(false);
  });

  it.each([
    ["de", "Die Datei wurde mit einer neueren Version von eLamX erstellt (Dateiformat 3). Bitte aktualisieren Sie eLamX Web."],
    ["en", "The file was created with a newer version of eLamX (file format 3). Please update eLamX Web."],
  ] as const)("says it in words where it is too new (%s)", async (locale, text) => {
    const message = await importProject(REFERENCE.replace('<elamx version="1"', '<elamx version="3"')).catch((e: unknown) => (e instanceof Error ? e.message : String(e)));
    expect(isNewerFile(message)).toBe(true);
    expect(translate(locale, "coreError.plain", { message: String(message) })).toBe(text);
  });
});
