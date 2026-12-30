import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { de, en } from "./detailMessages";

/** Codes of a generated union with the names of their fields. */
function codes(type: string): [string, string[]][] {
  const source = readFileSync(new URL(`../../lib/generated/${type}.ts`, import.meta.url), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "");
  return [...source.matchAll(/\{ "code": "(\w+)",?([^}]*)\}/g)].map(([, code, fields]) => [
    code,
    [...fields.matchAll(/(\w+): /g)].map(([, field]) => field),
  ]);
}

describe("messages of the details", () => {
  it.each([["error", "DetailError"], ["note", "DetailNote"]])("has a text for every %s", (kind, type) => {
    const found = codes(type);
    expect(found.length).toBeGreaterThan(20);
    const texts = (catalog: Record<string, string>) =>
      Object.keys(catalog).filter((key) => key.startsWith(`detailMessages.${kind}.`)).sort();
    const expected = found.map(([code]) => `detailMessages.${kind}.${code}`).sort();
    expect(texts(en)).toEqual(expected);
    expect(texts(de)).toEqual(expected);
    for (const [code, fields] of found) {
      for (const catalog of [en, de] as Record<string, string>[]) {
        const used = [...catalog[`detailMessages.${kind}.${code}`].matchAll(/\{(\w+)\}/g)].map(([, name]) => name);
        expect([...new Set(used)].filter((name) => !fields.includes(name)), code).toEqual([]);
      }
    }
  });
});
