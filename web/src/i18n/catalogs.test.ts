import { describe, expect, it } from "vitest";
import { en } from "./en";
import { de } from "./de";
import { PARTS } from "./parts";
import { translate, type Locale } from "./index";

// TypeScript already guarantees that every catalog has every key: `Messages`
// is derived from `en`, so a missing or misspelled key is a compile error.
// What it cannot check is the CONTENT of a translation, and the one part of
// the content that is machine-readable is the placeholders: a German string
// that writes {anzahl} where the English one writes {count} renders the
// literal braces at runtime, in the one language nobody testing in English
// would see.
const placeholders = (template: string): string[] =>
  [...template.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("the message catalogs", () => {
  it("use the same placeholders in every language", () => {
    const mismatched: string[] = [];
    for (const key of Object.keys(en) as (keyof typeof en)[]) {
      const source = placeholders(en[key]);
      const target = placeholders(de[key]);
      if (source.join(",") !== target.join(",")) {
        mismatched.push(`${key}: en={${source}} de={${target}}`);
      }
    }
    expect(mismatched).toEqual([]);
  });

  it("translate every key rather than leaving the English text in place", () => {
    // Not every string HAS to differ - "Puck" is "Puck" - so this only flags
    // the long ones, where an identical string is a forgotten translation
    // rather than a word that is the same in both languages.
    const untranslated = (Object.keys(en) as (keyof typeof en)[]).filter(
      (key) => en[key].length > 60 && en[key] === de[key],
    );
    expect(untranslated).toEqual([]);
  });

  it("keeps every area's keys under the area's own name", () => {
    const strays = Object.entries(PARTS).flatMap(([name, part]) =>
      Object.keys(part.en).filter((key) => !key.startsWith(`${name}.`)),
    );
    expect(strays).toEqual([]);
  });

  it("has no empty message", () => {
    const empty = (Object.keys(en) as (keyof typeof en)[]).filter(
      (key) => en[key].trim() === "" || de[key].trim() === "",
    );
    expect(empty).toEqual([]);
  });
});

describe("translate", () => {
  it("interpolates by name and leaves an unknown placeholder alone", () => {
    expect(translate("en", "plateView.layerOption", { nr: 2, angle: 45 })).toBe("Ply 2 (45°)");
    expect(translate("en", "plateView.layerOption", { nr: 2 })).toContain("{angle}");
  });

  it("falls back to English rather than taking the app down on a locale it does not have", () => {
    // Not hypothetical: a stored `elamx.locale` that is not "en" or "de"
    // indexed CATALOGS with nothing, and the first component to translate a
    // string threw on every load, leaving a blank page and no way back except
    // the developer console.
    expect(translate("xx" as Locale, "app.title")).toBe(en["app.title"]);
  });
});
