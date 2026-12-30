// @vitest-environment jsdom
import { getDefaultStore } from "jotai";
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { expect, it } from "vitest";
import { materialsAtom } from "../../store/materialsAtoms";
import { historyAtom } from "./controller";
import { useProjectHistory } from "./useProjectHistory";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

it("ends a step with the field, also where the browser does not say that it was left", async () => {
  const page = document.body.appendChild(document.createElement("div"));
  const root = createRoot(page);
  const App = () => (useProjectHistory(), createElement("p"));
  await act(async () => root.render(createElement(App)));
  const store = getDefaultStore();
  const type = (rho: number) => store.set(materialsAtom, (ms) => ms.map((m) => ({ ...m, rho })));
  const steps = () => store.get(historyAtom)!.past.length;
  const enter = () => {
    const field = document.body.appendChild(document.createElement("input"));
    field.focus();
    return field;
  };
  const first = enter();
  type(1);
  // The window goes and comes back: still the same typing.
  first.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
  first.dispatchEvent(new FocusEvent("focusin", { bubbles: true }));
  type(12);
  expect(steps()).toBe(1);
  first.remove();
  enter();
  type(5);
  expect(steps()).toBe(2);
  await act(async () => root.unmount());
});
