import { beforeEach, describe, expect, it } from "vitest";
import { createStore, Provider, type Atom } from "jotai";
import { createElement, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryRouter } from "react-router-dom";
import { defaultMaterial } from "../lib/constants";
import type { Loadable } from "../lib/loadable";
import type { MaterialDto } from "../lib/types";
import { cltStaleFamily, layerResultsFamily } from "../store/derivedAtoms";
import { defaultLaminateConfig, laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { LayerResultsPanel } from "./LayerResultsPanel";

// The pages and result lines as they are rendered, on results of the real
// core: what a reader is told, not what an atom holds.

let id = 0;
let ID = "";
beforeEach(() => {
  localStorage.clear();
  ID = `page-${++id}`;
});

type Store = ReturnType<typeof createStore>;

function laminate(material: Partial<MaterialDto> = {}, angles = [0, 90]): Store {
  const store = createStore();
  // Mounted first: without a window its storage is empty, and mounting reads it.
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK", ...material }]);
  store.set(laminateConfigFamily(ID), {
    ...defaultLaminateConfig(ID, "L", ""),
    symmetric: true,
    layers: angles.map((angle, i) => ({
      id: `l${i}`,
      name: "",
      angle,
      thickness: 0.25,
      materialId: "m",
      criterionId: "max_stress" as const,
    })),
  });
  return store;
}

/** Waits until a calculation belongs to the current input. */
async function settled(store: Store, state: Atom<boolean> | Atom<Loadable<unknown>>): Promise<void> {
  const done = () => {
    const value = store.get(state as Atom<boolean | Loadable<unknown>>);
    return typeof value === "boolean" ? !value : value.state === "hasError" || (value.state === "hasData" && !value.stale);
  };
  await new Promise<void>((resolve) => {
    const stop = store.sub(state as Atom<unknown>, () => done() && resolve());
    if (done()) resolve();
    void stop;
  });
}

function html(store: Store, Page: ComponentType<{ laminateId: string }>): string {
  return renderToStaticMarkup(
    createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(Page, { laminateId: ID }))),
  );
}

describe("the ply table", () => {
  it("does not show a missing strength as a failed ply", async () => {
    const store = laminate({ r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 });
    store.sub(layerResultsFamily(ID), () => {});
    await settled(store, cltStaleFamily(ID));
    const page = html(store, LayerResultsPanel);
    expect(page).not.toContain("0,000");
    expect(page).not.toMatch(/class="[^"]*\b(failed|failing|critical)\b/);
    expect(page).toContain("nicht bestimmbar");
    expect(page).toContain("Festigkeitswerte fehlen bei CFK");
  });

  it("still shows a ply that fails", async () => {
    const store = laminate({ r_par_ten: 1 });
    store.sub(layerResultsFamily(ID), () => {});
    await settled(store, cltStaleFamily(ID));
    const page = html(store, LayerResultsPanel);
    expect(page).toMatch(/class="[^"]*\bfailing\b/);
    expect(page).not.toContain("nicht bestimmbar");
  });
});
