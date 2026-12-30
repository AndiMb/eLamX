import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { de, en } from "./messages";

/** Codes of a generated union with the names of their fields. */
function codes(type: string): [string, string[]][] {
  const source = readFileSync(new URL(`../../lib/generated/${type}.ts`, import.meta.url), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "");
  return [...source.matchAll(/\{ "code": "(\w+)",?([^}]*)\}/g)].map(([, code, fields]) => [
    code,
    [...fields.matchAll(/(\w+): /g)].map(([, field]) => field),
  ]);
}

/** What the app adds to the fields: the two ways to read a number. */
const ADDED: Record<string, string[]> = { ambiguous: ["thousands", "decimal"] };

describe("messages of the details", () => {
  it.each([["error", "DetailError"], ["note", "DetailNote"]])("has a text for every %s", (kind, type) => {
    const found = codes(type);
    expect(found.length).toBeGreaterThan(20);
    const texts = (catalog: Record<string, string>) =>
      Object.keys(catalog).filter((key) => key.startsWith(`${kind}.`)).sort();
    const expected = found.map(([code]) => `${kind}.${code}`).sort();
    expect(texts(en)).toEqual(expected);
    expect(texts(de)).toEqual(expected);
    for (const [code, fields] of found) {
      for (const catalog of [en, de] as Record<string, string>[]) {
        const used = [...catalog[`${kind}.${code}`].matchAll(/\{(\w+)\}/g)].map(([, name]) => name);
        expect([...new Set(used)].filter((name) => ![...fields, ...(ADDED[code] ?? [])].includes(name)), code).toEqual([]);
      }
    }
  });
});
