import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { createStore, Provider } from "jotai";
import { createElement } from "react";
import { prerender } from "react-dom/static";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { importProject } from "../../lib/projectFile";
import { cornerDetail, notchDetail, type Detail } from "../../store/detailAtoms";
import { cutoutInputFamily, cutoutResponseFamily } from "../../store/cutoutAtoms";
import { laminateIdsAtom } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { loadProjectAtom } from "../../store/projectAtoms";
import { loadableSpringInFamily, springInInputFamily, springInResponseFamily } from "../../store/springInAtoms";
import { CutoutSummary } from "../CutoutSummary";
import { SpringInSummary } from "../SpringInSummary";

// The line in the head of a hole and of a corner, with their checks.

vi.hoisted(() => {
  const media = { matches: false, addEventListener: () => {}, removeEventListener: () => {} };
  vi.stubGlobal("window", { localStorage, matchMedia: () => media, addEventListener: () => {}, removeEventListener: () => {} });
});
beforeEach(() => localStorage.clear());

async function open(name: string) {
  const store = createStore();
  store.sub(materialsAtom, () => {});
  const file = new URL(`../../../../elamx-core/core/tests/golden/java/${name}example1.elamx`, import.meta.url);
  store.set(loadProjectAtom, await importProject(readFileSync(fileURLToPath(file), "utf8")));
  return { store, id: store.get(laminateIdsAtom)[0] };
}

async function line(store: ReturnType<typeof createStore>, component: typeof CutoutSummary, id: string, detail: Detail<unknown>) {
  store.sub(detail.stale(id), () => {});
  await new Promise<void>((resolve) => {
    const look = () => void (store.get(detail.result(id)).state !== "loading" && !store.get(detail.stale(id)) && resolve());
    store.sub(detail.result(id), look);
    store.sub(detail.stale(id), look);
    look();
  });
  const { prelude } = await prerender(createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(component, { laminateId: id }))));
  const markup = await new Response(prelude).text();
  return { tone: /result-verdict (\w+)/.exec(markup)?.[1], text: markup.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ") };
}

describe("the result line", () => {
  it("of a cutout names the reserve factor of the notch, and that it fails", async () => {
    const { store, id } = await open("notch");
    await store.get(cutoutResponseFamily(id));
    const holds = await line(store, CutoutSummary, id, notchDetail);
    expect(holds.tone).toBe("holds");
    expect(holds.text).toContain("1,797");
    store.set(cutoutInputFamily(id), (input) => ({ ...input, n_x: 3 * input.n_x }));
    await store.get(cutoutResponseFamily(id));
    const fails = await line(store, CutoutSummary, id, notchDetail);
    expect(fails.tone).toBe("fails");
    expect(fails.text).toContain("0,599");
    store.set(cutoutInputFamily(id), (input) => ({ ...input, n_x: 0, n_y: 5 }));
    // The check does not apply: that is no neutral result either.
    expect((await line(store, CutoutSummary, id, notchDetail)).tone).toBe("fails");
  });

  it("of a corner names the reserve factor of the corner, and that it fails", async () => {
    const { store, id } = await open("strength");
    const corner = store.get(laminateIdsAtom).find((l) => store.get(springInInputFamily(l)).opening_moment) ?? id;
    await store.get(springInResponseFamily(corner));
    const holds = await line(store, SpringInSummary, corner, cornerDetail);
    expect(holds.tone).toBe("holds");
    expect(holds.text).toContain("3,101");
    store.set(springInInputFamily(corner), (input) => ({ ...input, opening_moment: 600 }));
    const fails = await line(store, SpringInSummary, corner, cornerDetail);
    expect(fails.tone).toBe("fails");
    expect(fails.text).toContain("0,775");
    store.set(springInInputFamily(corner), (input) => ({ ...input, opening_moment: -600 }));
    store.sub(loadableSpringInFamily(corner), () => {});
    await store.get(springInResponseFamily(corner));
    expect((await line(store, SpringInSummary, corner, cornerDetail)).tone).toBe("neutral");
  });
});
