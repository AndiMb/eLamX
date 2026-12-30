import { describe, expect, it } from "vitest";
import { atom, createStore } from "jotai";
import { loadableWithLastValue, staleOf } from "./loadable";

describe("a result while the next one is computed", () => {
  it("stays, and is marked as belonging to the input before", async () => {
    const store = createStore();
    const input = atom(1);
    const release: (() => void)[] = [];
    const result = atom(async (get) => {
      const value = get(input);
      await new Promise<void>((resolve) => release.push(resolve));
      if (value < 0) throw new Error("negative");
      return value * 10;
    });
    const shown = loadableWithLastValue(result);
    const stale = staleOf(shown);
    store.sub(stale, () => {});
    const settle = async () => {
      release.pop()!();
      await new Promise((resolve) => setTimeout(resolve, 0));
    };

    expect(store.get(shown)).toEqual({ state: "loading" });
    expect(store.get(stale)).toBe(true);
    await settle();
    expect(store.get(shown)).toEqual({ state: "hasData", data: 10 });
    expect(store.get(stale)).toBe(false);

    store.set(input, 2);
    expect(store.get(shown)).toEqual({ state: "hasData", data: 10, stale: true });
    store.set(input, 3);
    expect(store.get(stale)).toBe(true);
    await settle();
    expect(store.get(shown)).toEqual({ state: "hasData", data: 30 });

    store.set(input, -1);
    await settle();
    expect(store.get(shown).state).toBe("hasError");
    expect(store.get(stale)).toBe(false);
  });
});
