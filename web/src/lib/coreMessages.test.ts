import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { translate } from "../i18n";
import { coreMessage } from "./coreMessages";
import { defaultMaterial } from "./constants";
import { elamx } from "./wasm";
import { laminateDtoOf } from "../store/derivedAtoms";
import { exampleLaminateConfig } from "../store/laminateAtoms";
import { defaultCutoutInput } from "../store/cutoutAtoms";
import { defaultVibrationInput } from "../store/vibrationAtoms";
import { defaultSweep } from "./study/model";
import { sweepTable } from "./study/tables";
import type { SweepLayout } from "./study/sweep";

const de = (message: string) => translate("de", "coreError.plain", { message });
const en = (message: string) => translate("en", "coreError.plain", { message });
const CORE = fileURLToPath(new URL("../../../elamx-core/", import.meta.url));

/** Every message in the core's sources, its variable parts filled with "3". */
function messagesInTheCore(): string[] {
  const files = ["core/src/", "wasm/src/"].flatMap((dir) =>
    readdirSync(CORE + dir, { recursive: true, encoding: "utf8" })
      .filter((f) => f.endsWith(".rs") && !/(^|[\\/])tests\.rs/.test(f))
      .map((f) => readFileSync(CORE + dir + f, "utf8").split("#[cfg(test)]")[0]),
  );
  const literal = String.raw`\s*"((?:[^"\\]|\\.)*)"`;
  const found = files.flatMap((source) => [
    // What an error type says of itself, ...
    ...[...source.matchAll(/Display for \w+ \{([^]*?)\n\}/g)].flatMap((m) => [
      ...m[1].matchAll(new RegExp(String.raw`write!\(\s*f,${literal}`, "g")),
    ]),
    // ... and what is written where it goes wrong.
    ...source.matchAll(new RegExp(String.raw`(?:Err|\|\||CriterionError)\(?\s*(?:CriterionError\()?format!\(${literal}`, "g")),
    ...source.matchAll(new RegExp(String.raw`CriterionError\(${literal}`, "g")),
  ]);
  return [...new Set(found.map((m) => m[1]))]
    .filter((text) => /[a-z]{3}/i.test(text.replace(/\{[^}]*\}/g, "")))
    .map((text) => text.replace(/\{[^}]*\}/g, "3"));
}

describe("the core's messages", () => {
  it("all have a translation", () => {
    const messages = messagesInTheCore();
    // So that a changed way of writing them does not pass as "none missing".
    expect(messages.length).toBeGreaterThan(45);
    const sample = messages.flatMap((m) => {
      // What is written for a part here is one of a few words there.
      if (m === "Material '3': 3 '3' ist nicht im Projekt") return ["Material '3': Faser '3' ist nicht im Projekt", "Material '3': Matrix '3' ist nicht im Projekt"];
      if (m === "too many 3: at most 3 are possible")
        return ["too many parents or children: at most 3 are possible", "too many partly filled stacks that carry the load: at most 3 are possible"];
      if (m === "3 = 3 is not admissible, the value 3")
        return ["3 = 3 is not admissible, the value must not be negative", "3 = 3 is not admissible, the value must be greater than 0"];
      return m.endsWith(":") ? [`${m} R_shear`] : [m];
    });
    // A message listed here needs an entry in lib/coreMessages.ts.
    expect(sample.filter((m) => coreMessage(m, ".") === null)).toEqual([]);
  });

  it("are said in the language of the page, with its numbers", () => {
    const message = "the bend radius 1.5 mm is smaller than half the laminate thickness 2 mm, so the inner surface would turn inside out";
    expect(de(message)).toBe("Der Biegeradius von 1,5 mm ist kleiner als die halbe Laminatdicke (2 mm).");
    expect(en(message)).toBe("The bend radius of 1.5 mm is smaller than half the laminate thickness (2 mm).");
    expect(en("Das Laminat verweist auf das Material 'x', das nicht übergeben wurde")).toBe("The material 'x' does not exist (any more).");
  });

  it("of the reader of project files are English on an English page", async () => {
    expect(en("Laminat 'wing', Lage '3', <thickness>: '1,5' ist keine Zahl")).toBe("Laminate 'wing', Ply '3', <thickness>: '1,5' is not a number.");
    expect(de("Laminat 'wing', Lage '3', <thickness>: '1,5' ist keine Zahl")).toBe("Laminat 'wing', Lage '3', <thickness>: „1,5“ ist keine Zahl.");
    const said = await elamx.import_elamx("<other/>").catch((error: unknown) => en(String(error)));
    expect(said).toBe("This is not an eLamX file: the element <elamx> is missing.");
  });

  it("are translated inside one another", () => {
    expect(de("no reserve factor for ply 2: missing strengths (not greater than zero): R_shear")).toBe(
      "Für Lage 2 gibt es keinen Reservefaktor. Es fehlen Festigkeiten: R_shear.",
    );
  });

  it("stay as they are where they are not known", () => {
    expect(de("something entirely new: 1.5")).toBe("something entirely new: 1.5");
    expect(de("Error: something entirely new")).toBe("Error: something entirely new");
    // A name is not a number, and a message is nothing to search placeholders in.
    expect(de("material '1.5 mm {id}' not found")).toBe("Das Material „1.5 mm {id}“ gibt es nicht (mehr).");
  });

  it("give the reason of a gap in a study", () => {
    const layout = { x: { variation: defaultSweep("l").x, values: [0] }, y: null, outputs: ["f1"] } as unknown as SweepLayout;
    const gap = { ok: false as const, reason: "the laminate has no layers" };
    const table = sweepTable("S", layout, [gap], "rf", (key, params) => translate("de", key, params));
    expect(table.rows[0].at(-1)).toBe("Das Laminat hat keine Lagen.");
  });

  it("arrive translated from the real core, inside a page's own sentence", async () => {
    const material = { ...defaultMaterial(), rho: 0 };
    const laminate = laminateDtoOf(exampleLaminateConfig("l", material.id));
    const materials = { [material.id]: material };
    const say = async (call: Promise<string>, key: "vibration.error" | "cutout.error") =>
      call.then(
        () => "no error",
        (error: unknown) => translate("de", key, { message: String(error) }),
      );
    expect(await say(elamx.compute_vibration(JSON.stringify({ laminate, materials, input: defaultVibrationInput() })), "vibration.error")).toContain(
      "Das Laminat hat keine Masse",
    );
    const input = { ...defaultCutoutInput(), geometry: { shape: "circular", a: 0 } };
    expect(await say(elamx.compute_cutout(JSON.stringify({ laminate, materials, input })), "cutout.error")).toContain(
      "Die Maße des Ausschnitts müssen größer als 0 sein.",
    );
    // Not JSON the core knows: its reader's own words, framed.
    expect(await say(elamx.compute_cutout("{}"), "cutout.error")).toMatch(/kann die Eingabe nicht lesen: missing field/);
  });
});

it("writes the core's numbers with six digits", () => {
  const poisson = "the material 'm' is not admissible: |nue12| = 0.3 must be smaller than sqrt(E1/E2) = 0.11832159566199232. Are E1 and E2 swapped?";
  expect(coreMessage(poisson, ",")?.params).toMatchObject({ value: "0,3", max: "0,118322" });
});
