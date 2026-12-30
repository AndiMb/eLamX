import { afterEach, describe, expect, it, vi } from "vitest";
import { createStore, getDefaultStore } from "jotai";
import { changesAtom, CHANGES_THAT_MATTER, deletesAfterAWeek, isQuotaError, persistedAtom, storageFullAtom, watchStorage } from "./storage";
import { historyAtom, type ProjectHistory } from "../history";

function browser({ webkit = false, standalone = false, installed = false } = {}) {
  const target = new EventTarget();
  vi.stubGlobal("window", {
    ...(webkit ? { GestureEvent: class {} } : {}),
    matchMedia: () => ({ matches: installed }),
    addEventListener: target.addEventListener.bind(target),
  });
  const persist = vi.fn(async () => true);
  const navigator = { userAgent: "Chrome/159.0", standalone, storage: { persist, persisted: async () => false } };
  vi.stubGlobal("navigator", navigator);
  return { target, persist, navigator };
}

const changes = (count: number) => ({ past: Array.from({ length: count }) }) as unknown as ProjectHistory;
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

afterEach(() => {
  vi.unstubAllGlobals();
  const store = getDefaultStore();
  store.set(historyAtom, null);
  store.set(persistedAtom, null);
  store.set(storageFullAtom, false);
});

describe("where a project can get lost", () => {
  it("is Safari's engine, unless eLamX was started from the home screen", () => {
    browser();
    expect(deletesAfterAWeek()).toBe(false);
    browser({ webkit: true });
    expect(deletesAfterAWeek()).toBe(true);
    browser({ webkit: true, standalone: true });
    expect(deletesAfterAWeek()).toBe(false);
    browser({ webkit: true, installed: true });
    expect(deletesAfterAWeek()).toBe(false);
  });

  it("matters after a few changes, not after the first", () => {
    const store = createStore();
    expect(store.get(changesAtom)).toBe(0);
    store.set(historyAtom, changes(CHANGES_THAT_MATTER - 1));
    expect(store.get(changesAtom)).toBeLessThan(CHANGES_THAT_MATTER);
    store.set(historyAtom, changes(CHANGES_THAT_MATTER + 40));
    expect(store.get(changesAtom)).toBe(CHANGES_THAT_MATTER);
  });
});

describe("protected storage", () => {
  it("is asked for with the first change, and once", async () => {
    const { persist } = browser();
    watchStorage();
    await tick();
    expect(persist).not.toHaveBeenCalled();
    getDefaultStore().set(historyAtom, changes(1));
    getDefaultStore().set(historyAtom, changes(2));
    await tick();
    expect(persist).toHaveBeenCalledTimes(1);
    expect(getDefaultStore().get(persistedAtom)).toBe(true);
  });

  it("is not asked for in Firefox, which would ask the reader out of the blue", async () => {
    const { persist, navigator } = browser();
    navigator.userAgent = "Mozilla/5.0 Gecko/20100101 Firefox/150.0";
    watchStorage();
    getDefaultStore().set(historyAtom, changes(1));
    await tick();
    expect(persist).not.toHaveBeenCalled();
  });
});

describe("a full storage", () => {
  it("is told from every other error, and reported", () => {
    const full = new DOMException("full", "QuotaExceededError");
    expect(isQuotaError(full)).toBe(true);
    expect(isQuotaError(new DOMException("no", "NotFoundError"))).toBe(false);
    expect(isQuotaError(new Error("QuotaExceededError"))).toBe(false);

    const { target } = browser();
    watchStorage();
    target.dispatchEvent(Object.assign(new Event("error"), { error: new Error("other") }));
    expect(getDefaultStore().get(storageFullAtom)).toBe(false);
    target.dispatchEvent(Object.assign(new Event("error"), { error: full }));
    expect(getDefaultStore().get(storageFullAtom)).toBe(true);
  });
});
