// @vitest-environment jsdom
//
// "Full screen" in the menu: what the browser says is what it shows, however
// full screen was left, and a browser that cannot or will not does no harm.
import { createStore, Provider } from "jotai";
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { MemoryRouter } from "react-router-dom";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { TopBar } from "./TopBar";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root;
let page: HTMLElement;
/** What `(display-mode: fullscreen)` says: F11, or an app installed that way. */
let wholeWindow = false;
const refused: unknown[] = [];
const onRefused = (reason: unknown) => void refused.push(reason);

const own = document as unknown as Record<string, unknown>;
const element = document.documentElement as unknown as Record<string, unknown>;
const define = (target: object, key: string, value: unknown) => Object.defineProperty(target, key, { value, configurable: true, writable: true });
const tell = (event: string) => act(async () => void document.dispatchEvent(new Event(event)));

beforeEach(() => {
  wholeWindow = false;
  window.matchMedia = ((media: string) => ({
    get matches() {
      return media.includes("display-mode: fullscreen") && wholeWindow;
    },
    media,
    addEventListener() {},
    removeEventListener() {},
  })) as never;
  HTMLElement.prototype.hidePopover ??= () => {};
  refused.length = 0;
  process.on("unhandledRejection", onRefused);
});

afterEach(async () => {
  await act(async () => root.unmount());
  page.remove();
  for (const key of ["fullscreenEnabled", "fullscreenElement", "exitFullscreen", "webkitFullscreenEnabled", "webkitFullscreenElement", "webkitExitFullscreen"]) delete own[key];
  for (const key of ["requestFullscreen", "webkitRequestFullscreen"]) delete element[key];
  delete (window as { elamxDesktop?: unknown }).elamxDesktop;
  process.off("unhandledRejection", onRefused);
});

async function show() {
  page = document.body.appendChild(document.createElement("div"));
  root = createRoot(page);
  await act(async () => root.render(createElement(Provider, { store: createStore() }, createElement(MemoryRouter, null, createElement(TopBar)))));
  const menu = page.querySelector<HTMLElement>(".topbar-menu + .menu")!;
  await act(async () => void menu.dispatchEvent(Object.assign(new Event("toggle"), { newState: "open" })));
}

const entry = () => [...page.querySelectorAll<HTMLButtonElement>("[role=menuitem]")].find((b) => /full screen/i.test(b.textContent!));
const press = () => act(async () => entry()!.click());

function able(prefix = "") {
  const name = (plain: string, prefixed: string) => (prefix ? prefixed : plain);
  const at = name("fullscreenElement", "webkitFullscreenElement");
  const request = vi.fn(() => void define(document, at, document.documentElement));
  const exit = vi.fn(() => void define(document, at, null));
  define(document, name("fullscreenEnabled", "webkitFullscreenEnabled"), true);
  define(document, at, null);
  define(document.documentElement, name("requestFullscreen", "webkitRequestFullscreen"), request);
  define(document, name("exitFullscreen", "webkitExitFullscreen"), exit);
  return { request, exit, at, changed: name("fullscreenchange", "webkitfullscreenchange") };
}

it.each(["", "webkit"])("enters and leaves full screen, and follows the browser (%s)", async (prefix) => {
  const { request, exit, at, changed } = able(prefix);
  await show();
  expect(entry()!.textContent).toBe("Full screen");
  expect(entry()!.querySelector("svg")).not.toBeNull();
  await press();
  expect(request).toHaveBeenCalledTimes(1);
  await tell(changed);
  expect(entry()!.textContent).toBe("Exit full screen");
  await press();
  expect(exit).toHaveBeenCalledTimes(1);
  await tell(changed);
  expect(entry()!.textContent).toBe("Full screen");
  // Left with Escape: nobody pressed the entry.
  await press();
  await tell(changed);
  define(document, at, null);
  await tell(changed);
  expect(entry()!.textContent).toBe("Full screen");
});

it("is not there where the browser cannot", async () => {
  await show();
  expect(page.querySelectorAll("[role=menuitem]").length).toBeGreaterThan(5);
  expect(entry()).toBeUndefined();
});

it("is not there where the window is full screen already", async () => {
  able();
  wholeWindow = true;
  await show();
  expect(entry()).toBeUndefined();
});

it("is left to the desktop window's own menu", async () => {
  able();
  (window as { elamxDesktop?: unknown }).elamxDesktop = { platform: "win32", ready() {}, setLocale() {}, onProjectOpened: () => () => {} };
  await show();
  expect(page.querySelectorAll("[role=menuitem]").length).toBeGreaterThan(5);
  expect(entry()).toBeUndefined();
});

it("offers the way back although the window then counts as full screen too", async () => {
  const { at } = able();
  define(document, at, document.documentElement);
  wholeWindow = true;
  await show();
  expect(entry()!.textContent).toBe("Exit full screen");
});

it.each([
  ["refuses", () => Promise.reject(new TypeError("Permissions check failed"))],
  ["throws", () => { throw new TypeError("not allowed"); }],
])("leaves everything as it is when the browser %s", async (_, request) => {
  able();
  define(document.documentElement, "requestFullscreen", request);
  await show();
  await press();
  await act(async () => new Promise((resolve) => setTimeout(resolve, 10)));
  expect(entry()!.textContent).toBe("Full screen");
  expect(refused).toEqual([]);
});
