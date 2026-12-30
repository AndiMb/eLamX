// @vitest-environment jsdom
import { createStore, Provider } from "jotai";
import { act, createElement, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { MemoryRouter } from "react-router-dom";
import { afterEach, beforeEach, expect, it } from "vitest";
import { defaultMaterial } from "../lib/constants";
import { emptyLoads } from "../lib/types";
import { addLaminateAtom, laminateConfigFamily, laminateIdsAtom } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { optimizationInputAtom, optimizationStateAtom } from "../store/optimizationAtoms";
import { addStudyAtom, studiesAtom } from "../store/studyAtoms";
import { OptimizationModuleContent } from "./OptimizationModuleContent";
import { SweepEditor } from "./SweepEditor";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
window.matchMedia ??= ((media: string) => ({ matches: false, media, addEventListener() {}, removeEventListener() {} })) as never;

let root: Root;
let page: HTMLElement;
let store: ReturnType<typeof createStore>;
let laminate: string;
const render = (node: ReactNode) =>
  act(async () => root.render(createElement(Provider, { store }, createElement(MemoryRouter, null, node))));

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("elamx.locale", JSON.stringify("de"));
  store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK" }]);
  store.set(laminateIdsAtom, []);
  laminate = store.set(addLaminateAtom, "m");
  page = document.body.appendChild(document.createElement("div"));
  root = createRoot(page);
});
afterEach(async () => {
  await act(async () => root.unmount());
  page.remove();
});

async function type(input: HTMLInputElement, text: string) {
  await act(async () => {
    input.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

it("a laminate from the search has the loads it was found for", async () => {
  store.set(laminateConfigFamily(laminate), (c) => ({ ...c, loadCases: [{ ...c.loadCases[0], name: "Zug", dofValues: [300, 0, 20, 0, 0, 0], deltaT: -80 }] }));
  const setup = {
    ...store.get(optimizationInputAtom),
    material_id: "m",
    constraints: [
      { kind: "clt" as const, loads: { ...emptyLoads(), n_x: 300, n_xy: 20, delta_t: -80 } },
      { kind: "clt" as const, loads: { ...emptyLoads(), n_y: 50 }, transverse: { q_x: 60, q_y: 0 } },
    ],
  };
  const result = { angles: [0, 90], symmetric: true, layer_count: 4, min_reserve_factor: 1.5, thickness: 0.5, candidates: [] };
  store.set(optimizationStateAtom, { status: "done", result, outcome: { result, setup, optimizer: "sequential", candidates: [] } } as never);
  await render(createElement(OptimizationModuleContent));
  const adopt = [...page.querySelectorAll("button")].find((b) => b.textContent?.includes("Als Laminat übernehmen"))!;
  await act(async () => adopt.click());
  const created = store.get(laminateConfigFamily(store.get(laminateIdsAtom).at(-1)!));
  expect(created.layers.map((l) => l.angle)).toEqual([0, 90]);
  expect(created.loadCases).toMatchObject([
    { name: "Zug", dofValues: [300, 0, 20, 0, 0, 0], deltaT: -80 },
    { name: "Lastfall 2", dofValues: [0, 50, 0, 0, 0, 0], transverse: { q_x: 60, q_y: 0 } },
  ]);
});

it("a list of angles that is none leaves the angles alone, and starts no search", async () => {
  await render(createElement(OptimizationModuleContent));
  const input = page.querySelector<HTMLInputElement>(".search-angles input")!;
  const run = page.querySelector<HTMLButtonElement>(".search-run")!;
  const before = store.get(optimizationInputAtom).angles;
  await type(input, "0/9");
  expect(store.get(optimizationInputAtom).angles).toEqual([0, 9]);
  await type(input, "0/9x");
  expect(store.get(optimizationInputAtom).angles).toEqual(before);
  await act(async () => input.blur());
  expect(input.value).toBe("0/9x");
  expect(run.disabled).toBe(true);
  expect(page.textContent).toContain("In einem Feld steht keine gültige Eingabe");
  await act(async () => input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
  expect(input.value).toBe("0/±45/90");
  expect(input.getAttribute("aria-invalid")).toBe("false");
});

it("a study shows which plies it varies, and always varies one", async () => {
  store.set(laminateConfigFamily(laminate), (c) => ({
    ...c,
    layers: ["a", "b"].map((id) => ({ id, name: "", angle: 0, thickness: 0.25, materialId: "m", criterionId: "max_stress" as const })),
  }));
  store.set(addStudyAtom, { kind: "sweep", laminateId: laminate });
  const study = () => store.get(studiesAtom)[0] as Parameters<typeof SweepEditor>[0]["study"];
  const roles = () => [...page.querySelectorAll<HTMLSelectElement>(".study-layer-role select")];
  const choose = async (at: number, value: string) => {
    await act(async () => {
      roles()[at].value = value;
      roles()[at].dispatchEvent(new Event("change", { bubbles: true }));
    });
    await render(createElement(SweepEditor, { study: study() }));
  };
  await render(createElement(SweepEditor, { study: study() }));
  expect(roles().map((r) => r.value)).toEqual(["plus", "plus"]);
  await choose(1, "minus");
  expect(study().sweep.x).toMatchObject({ layers: ["a"], negated: ["b"] });
  await choose(1, "none");
  expect(study().sweep.x).toMatchObject({ layers: ["a"], negated: [] });
  expect(roles().map((r) => r.value)).toEqual(["plus", "none"]);
  expect(roles()[0].querySelector<HTMLOptionElement>('[value="none"]')!.disabled).toBe(true);
});
