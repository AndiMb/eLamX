// @vitest-environment jsdom
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { createStore, Provider } from "jotai";
import { act, createElement, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { MemoryRouter } from "react-router-dom";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { defaultMaterial } from "../lib/constants";
import { MODULE_VIEWS, type LaminateModule } from "../modules";
import { bucklingInputFamily } from "../store/bucklingAtoms";
import { activeLoadCaseFamily, defaultLaminateConfig, laminateConfigFamily, updateActiveLoadCaseAtom } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { EquationPanel } from "./EquationPanel";
import { SafeNumberInput } from "./SafeNumberInput";
import { ResultLine } from "./ResultLine";

// The number fields the way they are used: clicked, typed into, left.

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
window.matchMedia ??= ((media: string) => ({ matches: false, media, addEventListener() {}, removeEventListener() {} })) as never;

const ID = "fields";
let root: Root;
let page: HTMLElement;
let store: ReturnType<typeof createStore>;

beforeEach(async () => {
  localStorage.clear();
  localStorage.setItem("elamx.locale", JSON.stringify("de"));
  store = createStore();
  store.sub(materialsAtom, () => {});
  store.set(materialsAtom, [{ ...defaultMaterial(), id: "m", name: "CFK" }]);
  store.set(laminateConfigFamily(ID), {
    ...defaultLaminateConfig(ID, "L", ""),
    layers: [{ id: "l", name: "", angle: 0, thickness: 0.25, materialId: "m", criterionId: "max_stress" as const }],
  });
  store.sub(bucklingInputFamily(ID), () => {});
  store.set(bucklingInputFamily(ID), (c) => ({ ...c, n_x: 1, length: 9512.7 }));
  page = document.body.appendChild(document.createElement("div"));
  root = createRoot(page);
  const { Content } = MODULE_VIEWS.buckling as LaminateModule;
  // The page is a file of its own and is fetched first.
  for (let i = 0; i < 200 && !page.querySelector("label"); i++) {
    await act(async () => {
      root.render(
        createElement(
          Provider,
          { store },
          createElement(
            MemoryRouter,
            null,
            createElement(ResultLine, { tone: "holds", verdict: "Festigkeit erfüllt", scope: "" }),
            createElement(Content!, { laminateId: ID }),
          ),
        ),
      );
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
  }
});

afterEach(async () => {
  await act(async () => root.unmount());
  page.remove();
});

const caption = (text: string) => [...page.querySelectorAll("label")].find((l) => l.textContent?.startsWith(text))!;
const field = (text: string) => caption(text).control as HTMLInputElement;
const verdict = () => page.querySelector(".result-verdict")!.textContent;

async function type(input: HTMLInputElement, text: string) {
  await act(async () => {
    input.focus();
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}

describe("the caption of a signed field", () => {
  it("leads to the field and leaves its value alone", async () => {
    await act(async () => caption("nx").click());
    expect(store.get(bucklingInputFamily(ID)).n_x).toBe(1);
    expect(field("nx").tagName).toBe("INPUT");
  });
});

describe("the captions of the load table", () => {
  it("lead to a field that takes a number, and turn no sign", async () => {
    const state = () => store.get(activeLoadCaseFamily(ID));
    await act(async () => {
      store.set(updateActiveLoadCaseAtom, {
        laminateId: ID,
        update: (c) => ({ ...c, useStrain: [false, true, false, false, false, false], deltaT: -80, deltaH: 1, dofValues: [100, 0.002, 0, 0, 0, 0] }),
      });
      root.render(createElement(Provider, { store }, createElement(MemoryRouter, null, createElement(EquationPanel, { laminateId: ID }))));
    });
    const before = state();
    for (const [name, value] of [["nx", "100"], ["εy", "0,002"], ["ΔT", "-80,0"], ["Δc", "1,0"]]) {
      await act(async () => caption(name).click());
      expect(field(name).value).toBe(value);
    }
    expect(state()).toEqual(before);
    // A calculated value has no field to lead to.
    expect(caption("ny")).toBeUndefined();
  });
});

describe("a text that is not one number", () => {
  it.each([
    ["1.000", "1000 oder 1,000?"],
    ["1.000,5", "1000,5"],
    ["12x", "Keine gültige Zahl"],
    ["200 N", "Keine gültige Zahl"],
    ["", "Zahl fehlt"],
  ])("%j is named and stops the verdict", async (text, message) => {
    const input = field("nx");
    await type(input, text);
    await act(async () => input.blur());
    expect(store.get(bucklingInputFamily(ID)).n_x).toBe(1);
    expect(input.value).toBe(text);
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(document.getElementById(input.getAttribute("aria-describedby")!)!.textContent).toContain(message);
    expect(verdict()).toContain("Eingabe prüfen");

    await type(input, "1000");
    expect(store.get(bucklingInputFamily(ID)).n_x).toBe(1000);
    expect(input.getAttribute("aria-invalid")).toBeNull();
    expect(verdict()).toContain("Festigkeit erfüllt");
  });

  it("gives way to a change from outside, and to Escape", async () => {
    const input = field("nx");
    await type(input, "abc");
    await act(async () => input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    expect(input.value).toBe("1");
    await type(input, "abc");
    await act(async () => input.blur());
    await act(async () => store.set(bucklingInputFamily(ID), (c) => ({ ...c, n_x: 7 })));
    expect(input.value).toBe("7");
    expect(verdict()).toContain("Festigkeit erfüllt");
  });

  it("is a number beyond the limits as well, instead of another number", async () => {
    const before = store.get(bucklingInputFamily(ID)).m;
    await type(field("Termanzahl x"), "500");
    expect(store.get(bucklingInputFamily(ID)).m).toBe(before);
    expect(page.textContent).toMatch(/1 bis \d+/);
  });
});

it("may be empty where that is an answer, and only there", async () => {
  const seen: (number | null)[] = [];
  const Page = () => {
    const [value, setValue] = useState<number | null>(3);
    return createElement(SafeNumberInput, { optional: true, value, onChange: (v) => (seen.push(v), setValue(v)), "aria-label": "F" });
  };
  await act(async () => root.render(createElement(Provider, { store }, createElement(Page))));
  const input = page.querySelector("input")!;
  await type(input, "");
  await act(async () => input.blur());
  expect(seen).toEqual([null]);
  expect(input.value).toBe("");
  expect(input.getAttribute("aria-invalid")).toBeNull();
  await type(input, "4,5");
  expect(seen).toEqual([null, 4.5]);
  expect(input.value).toBe("4,5");
});

it("shows every digit while a field is edited", async () => {
  const input = field("Länge");
  await act(async () => input.focus());
  expect(input.value).toBe("9512,7");
});

// Not one page at a time: a caption around a signed field is a trap wherever
// it is written.
it("no <label> encloses a number field, and none is without a name", () => {
  const src = path.resolve(import.meta.dirname, "..");
  const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter((f) => f.endsWith(".tsx"));
  for (const file of files) {
    const text = readFileSync(path.join(src, file), "utf8");
    for (const [label] of text.matchAll(/<label\b[\s\S]*?<\/label>/g)) {
      expect(label, file).not.toMatch(/<(Quantity|SafeNumberInput|NumberInput)\b/);
    }
    if (/<(Quantity|SafeNumberInput)$|<(Quantity|SafeNumberInput)\s/m.test(text) && !/Field\b|PropertyRow|components.Quantity/.test(text)) {
      expect(text, file).toContain("aria-label");
    }
  }
});
