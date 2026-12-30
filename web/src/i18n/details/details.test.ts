import { describe, expect, it } from "vitest";
import { en as app } from "../en";
import { DETAIL_CATALOGS } from ".";

const { en, de } = DETAIL_CATALOGS as Record<string, Record<string, string>>;
const placeholders = (template: string) => [...template.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join();

describe("the texts of the details", () => {
  it("have the same placeholders in both languages and are never empty", () => {
    const wrong = Object.keys(en).filter((key) => placeholders(en[key]) !== placeholders(de[key]) || !en[key].trim() || !de[key].trim());
    expect(wrong).toEqual([]);
  });

  it("are translated", () => {
    expect(Object.keys(en).filter((key) => en[key].length > 40 && en[key] === de[key])).toEqual([]);
  });

  it("take no key of the app's catalog", () => {
    expect(Object.keys(en).filter((key) => key in app)).toEqual([]);
  });

  it("are all used", async () => {
    const files = import.meta.glob("../../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
    const source = Object.entries(files)
      .filter(([path]) => !path.includes("i18n") && !path.includes(".test."))
      .map(([, text]) => text)
      .join("\n");
    // Keys put together from a prefix and a value count by their prefix.
    const prefixes = [...source.matchAll(/`([\w.]+\.)\$\{/g)].map((m) => m[1]);
    const unused = Object.keys(en).filter((key) => !source.includes(`"${key}"`) && !prefixes.some((prefix) => key.startsWith(prefix)));
    expect(unused).toEqual([]);
  });
});
