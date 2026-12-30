import { readFileSync } from "node:fs";
import path from "node:path";
import { runInNewContext } from "node:vm";
import { expect, it } from "vitest";

// Which versions the service worker keeps, by the windows that are open.

const SCOPE = "https://example.org/eLamX/";
const source = readFileSync(path.resolve(import.meta.dirname, "../../../sw/sw.js"), "utf8").replace('"%RELEASE%"', '"new"');

/** What is stored after the window `sender` said that it has started. */
async function storedAfter(sender: string, open: string[]) {
  const stored = new Set(["old", "new"].map((release) => `elamx:/eLamX/:${release}`));
  const listeners: Record<string, (event: unknown) => void> = {};
  const self = {
    registration: { scope: SCOPE },
    clients: { matchAll: async () => open.map((id) => ({ id, url: SCOPE })) },
    addEventListener: (type: string, listener: (event: unknown) => void) => (listeners[type] = listener),
  };
  const caches = { keys: async () => [...stored], delete: async (name: string) => stored.delete(name) };
  runInNewContext(source, { self, caches, URL });
  let work: Promise<unknown> = Promise.resolve();
  listeners.message({ data: "started", source: { id: sender }, waitUntil: (p: Promise<unknown>) => (work = p) });
  await work;
  return [...stored].map((name) => name.split(":")[2]);
}

it.each([
  ["the only window", "a", ["a"], ["new"]],
  ["one of two", "a", ["a", "b"], ["old", "new"]],
  // It switches versions: its message arrives when it is gone already, and
  // the one window left is the one that needs the old version.
  ["a window that is just reloading", "a", ["b"], ["old", "new"]],
])("%s starts", async (_, sender, open, kept) => {
  expect(await storedAfter(sender, open)).toEqual(kept);
});
