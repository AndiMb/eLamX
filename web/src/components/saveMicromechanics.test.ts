// @vitest-environment jsdom
//
// What a fibre and a matrix give is calculated after the edit. A file saved in
// between had the new volume fraction with the properties of the one before.
import { createStore, Provider } from "jotai";
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { MemoryRouter } from "react-router-dom";
import { expect, it, vi } from "vitest";
import { runCommand } from "../lib/commands";
import { defaultMaterial, defaultMicroMechanics } from "../lib/constants";
import type { MaterialDto } from "../lib/types";
import type { ProjectSnapshot } from "../lib/projectFile";
import { materialsAtom } from "../store/materialsAtoms";
import { ProjectActions } from "./ProjectActions";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

// The core cannot be read in this environment. What counts is that its answer
// comes later; how it calculates is tested with the store.
vi.mock("../lib/wasm", async (original) => {
  const { elamx } = await original<typeof import("../lib/wasm")>();
  const resolve_micromechanics = async (request: string) => {
    const { materials } = JSON.parse(request) as { materials: MaterialDto[] };
    await new Promise((resolve) => setTimeout(resolve, 20));
    return JSON.stringify(materials.map((m) => ({ ...m, e_par: 1000 * m.micro!.phi })));
  };
  return { elamx: { ...elamx, resolve_micromechanics } };
});
const saved = vi.hoisted(() => [] as ProjectSnapshot[]);
vi.mock("../lib/projectFile", async (original) => ({
  ...(await original<typeof import("../lib/projectFile")>()),
  exportProject: async (project: ProjectSnapshot) => (saved.push(project), "<elamx/>"),
  downloadProject: () => {},
}));

it("saves a volume fraction with the properties that follow from it", async () => {
  const store = createStore();
  store.set(materialsAtom, [{ ...defaultMaterial(), e_par: 1000, micro: { ...defaultMicroMechanics("f1", "x1"), phi: 1 } }]);
  const root = createRoot(document.body.appendChild(document.createElement("div")));
  await act(async () => root.render(createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(ProjectActions)))));
  await act(async () => store.set(materialsAtom, (ms) => ms.map((m) => ({ ...m, micro: { ...m.micro!, phi: 0.5 } }))));
  await act(async () => {
    runCommand("file.save");
    await vi.waitFor(() => expect(saved).toHaveLength(1));
  });
  expect(saved[0].materials[0].micro!.phi).toBe(0.5);
  expect(saved[0].materials[0].e_par).toBe(500);
  await act(async () => root.unmount());
});
