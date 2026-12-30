import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

// `<Info>` brings a `<div>` along, which a `<p>` cannot hold: the browser ends
// the paragraph there, and React reports the markup as an error.
describe("an explanation behind a question mark", () => {
  it("never sits in a paragraph", () => {
    const root = fileURLToPath(new URL("..", import.meta.url));
    const files = readdirSync(root, { recursive: true, encoding: "utf8" }).filter((f) => f.endsWith(".tsx"));
    expect(files.length).toBeGreaterThan(50);
    const inParagraph = files.filter((f) => /<p[ >](?:(?!<\/p>)[^])*?<Info\b/.test(readFileSync(root + f, "utf8")));
    expect(inParagraph).toEqual([]);
  });
});
