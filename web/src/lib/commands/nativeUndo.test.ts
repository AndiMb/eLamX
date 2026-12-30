// @vitest-environment jsdom
//
// The browser's own undo - from its menu, a shake or a gesture on an iPad -
// reaches a field although it was left long ago: Safari puts the old text and
// the focus back into it. There it has to be the project's undo.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { registerCommand } from "./registry";
import { useGlobalShortcuts } from "./useGlobalShortcuts";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root;
let field: HTMLInputElement;
let stops: (() => void)[];
const undo = vi.fn();
const redo = vi.fn();

beforeEach(async () => {
  undo.mockClear();
  redo.mockClear();
  stops = [
    registerCommand({ id: "edit.undo", label: "command.undo", run: undo }),
    registerCommand({ id: "edit.redo", label: "command.redo", run: redo }),
  ];
  const Page = () => (useGlobalShortcuts(), createElement("input"));
  root = createRoot(document.body.appendChild(document.createElement("div")));
  await act(async () => root.render(createElement(Page)));
  field = document.querySelector("input")!;
});
afterEach(async () => {
  await act(async () => root.unmount());
  stops.forEach((stop) => stop());
  document.body.replaceChildren();
});

/** Whether the browser may go on with it. */
const ask = (inputType: string, cancelable = true) => field.dispatchEvent(new InputEvent("beforeinput", { inputType, bubbles: true, cancelable }));
const type = () => field.dispatchEvent(new InputEvent("input", { inputType: "insertText", bubbles: true }));

it("is the project's in a field that was left", () => {
  field.focus();
  type();
  field.blur();
  expect(ask("historyUndo")).toBe(false);
  expect(undo).toHaveBeenCalledTimes(1);
  expect(ask("historyRedo")).toBe(false);
  expect(redo).toHaveBeenCalledTimes(1);
});

it("is the project's in a field nobody has typed into", () => {
  field.focus();
  expect(ask("historyUndo")).toBe(false);
  expect(undo).toHaveBeenCalledTimes(1);
});

it("stays with the field while it is typed into", () => {
  field.focus();
  type();
  expect(ask("historyUndo")).toBe(true);
  expect(undo).not.toHaveBeenCalled();
});

it("touches nothing else, and nothing that cannot be stopped", () => {
  expect(ask("insertText")).toBe(true);
  expect(ask("historyUndo", false)).toBe(true);
  expect(undo).not.toHaveBeenCalled();
});
