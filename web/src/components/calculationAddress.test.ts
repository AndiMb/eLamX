// @vitest-environment jsdom
import { createStore, Provider } from "jotai";
import { act, createElement, Fragment, useEffect } from "react";
import { createRoot, type Root } from "react-dom/client";
import { HashRouter, MemoryRouter, Route, Routes, useLocation, useNavigate, type NavigateFunction } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { defaultMaterial } from "../lib/constants";
import { ModulePage, ProjectModulePage } from "../routes/ModulePage";
import { activeAnalysisIndex, addAnalysisAtom, removeAnalysisAtom, selectAnalysisAtom } from "../store/analysisAtoms";
import { activeLoadCaseFamily, addLaminateAtom, addLoadCaseAtom, laminateConfigFamily, laminateIdsAtom, loadCasesOf, selectedLoadCaseFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { placeAtom } from "../store/workspaceAtoms";
import { ProjectTree } from "./ProjectTree";

// Which of several calculations is open belongs to the address: a reload, the
// back button and a link all lead to the one that was meant.

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;
window.matchMedia ??= ((media: string) => ({ matches: false, media, addEventListener() {}, removeEventListener() {} })) as never;

type Store = ReturnType<typeof createStore>;
let root: Root;
let page: HTMLElement;
let store: Store;
let laminateId: string;
let address = "";
let go: NavigateFunction;

function Probe() {
  const { pathname, search } = useLocation();
  const navigate = useNavigate();
  useEffect(() => {
    address = pathname + search;
    go = navigate;
  });
  return null;
}

async function open(at: string, hash = false) {
  page = document.body.appendChild(document.createElement("div"));
  root = createRoot(page);
  const routes = createElement(
    Routes,
    null,
    createElement(Route, { path: "/laminates/:laminateId/modules/:moduleId", element: createElement(ModulePage) }),
    createElement(Route, { path: "/modules/:moduleId", element: createElement(ProjectModulePage) }),
    createElement(Route, { path: "*", element: null }),
  );
  await act(async () =>
    root.render(
      createElement(
        Provider,
        { store },
        hash
          ? createElement(HashRouter, null, routes, createElement(Probe))
          : createElement(MemoryRouter, { initialEntries: [at] }, createElement(Fragment, null, createElement(ProjectTree), routes, createElement(Probe))),
      ),
    ),
  );
}

const close = async () => {
  await act(async () => root.unmount());
  page.remove();
};
/** The project is in storage, what was open is not. */
const reload = async () => {
  await close();
  store.set(selectAnalysisAtom, { kind: "buckling", ownerId: laminateId, index: 0 });
  store.set(selectedLoadCaseFamily(laminateId), null);
  await open(address);
};
const row = (name: string) => [...page.querySelectorAll<HTMLAnchorElement>(".tree-node")].find((a) => a.textContent === name)!;
const click = (name: string) => act(async () => row(name).click());
const back = () => act(async () => void (await go(-1)));
const current = () => [...page.querySelectorAll('.tree-node[aria-current="page"]')].map((a) => a.textContent);
const active = () => store.get(activeAnalysisIndex("buckling", laminateId));

beforeEach(async () => {
  localStorage.clear();
  localStorage.setItem("elamx.locale", JSON.stringify("de"));
  store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK" }]);
  store.set(laminateIdsAtom, []);
  laminateId = store.set(addLaminateAtom, "m");
  for (let i = 0; i < 3; i++) store.set(addAnalysisAtom, { kind: "buckling", ownerId: laminateId, label: "Beulen" });
  store.set(addLoadCaseAtom, laminateId);
  await open("/");
});
afterEach(close);

describe("the address of a calculation", () => {
  it("leads back to the same one after a reload", async () => {
    await click("Beulen 3");
    expect(active()).toBe(2);
    await reload();
    expect(active()).toBe(2);
  });

  it("takes the back button through calculations of one kind", async () => {
    await click("Beulen 2");
    await click("Beulen 3");
    await back();
    expect(active()).toBe(1);
    await back();
    expect(address).toBe("/");
  });

  it("does the same for load cases", async () => {
    const [first, second] = loadCasesOf(store.get(laminateConfigFamily(laminateId))).map((c) => c.name);
    await click(second);
    await click(first);
    await back();
    expect(store.get(activeLoadCaseFamily(laminateId)).name).toBe(second);
    await reload();
    expect(store.get(activeLoadCaseFamily(laminateId)).name).toBe(second);
  });

  it("follows a number changed in the address by hand", async () => {
    await close();
    const module = `#/laminates/${laminateId}/modules/buckling`;
    const edit = (hash: string) =>
      act(async () => {
        window.location.hash = hash;
        await new Promise((resolve) => setTimeout(resolve, 20));
      });
    await edit(`${module}?nr=1`);
    await open("", true);
    for (const nr of [3, 2]) {
      await edit(`${module}?nr=${nr}`);
      expect(active()).toBe(nr - 1);
      expect(address).toContain(`nr=${nr}`);
    }
  });

  it("does not carry a refused text into the next load case", async () => {
    const [first, second] = loadCasesOf(store.get(laminateConfigFamily(laminateId))).map((c) => c.name);
    await click(first);
    const input = () => page.querySelector<HTMLInputElement>('.equation-state-field input')!;
    await act(async () => {
      input().focus();
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input(), "12x");
      input().dispatchEvent(new Event("input", { bubbles: true }));
    });
    await act(async () => input().blur());
    expect(input().value).toBe("12x");
    await click(second);
    expect(input().value).toBe("0,0");
    expect(input().getAttribute("aria-invalid")).toBeNull();
  });

  it("keeps what is typed when the first digit adds the calculation", async () => {
    await act(async () => void (await go("/modules/sandwich")));
    const input = () => page.querySelector<HTMLInputElement>("input[inputmode=decimal]")!;
    for (let i = 0; i < 1000 && !input(); i++) await act(async () => new Promise((resolve) => setTimeout(resolve, 20)));
    const field = input();
    await act(async () => field.focus());
    const before = field.value;
    for (const text of ["4", "49"]) {
      await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(field, text);
        field.dispatchEvent(new Event("input", { bubbles: true }));
      });
      expect(field.value).toBe(text);
    }
    await act(async () => field.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    expect(field.value).toBe(before);
  });

  it("follows a calculation that is added on the page", async () => {
    await click("Beulen 2");
    await act(async () => store.set(addAnalysisAtom, { kind: "buckling", ownerId: laminateId, label: "Beulen" }));
    expect(active()).toBe(3);
    await back();
    expect(active()).toBe(1);
  });

  it("marks one row of the tree as the current page", async () => {
    await click("Beulen 2");
    expect(current()).toEqual(["Beulen 2"]);
  });

  it("leads to the laminate where there is no such calculation", async () => {
    await act(async () => void (await go(`/laminates/${laminateId}/modules/vibration`)));
    expect(address).toBe(`/laminates/${laminateId}`);
    await click("Beulen 2");
    for (let i = 0; i < 3; i++) await act(async () => store.set(removeAnalysisAtom, { kind: "buckling", ownerId: laminateId, index: 0 }));
    expect(address).toBe(`/laminates/${laminateId}`);
    expect(store.get(placeAtom)?.moduleId).toBe("clt");
  });
});
