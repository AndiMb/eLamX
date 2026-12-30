import { createStore } from "jotai";
import { expect, it, vi } from "vitest";
import { ModuleCancelled, sandwichClient } from "../lib/modules/client";
import { calculateSandwichAtom, cancelOutdatedSandwichAtom, sandwichFailureAtom, sandwichRunAtom } from "./sandwichAtoms";

it("says that a changed input ended the calculation, and a cancel by hand that it did not", async () => {
  let stop = () => {};
  vi.spyOn(sandwichClient, "run").mockImplementation(() => ({
    promise: new Promise<never>((_, reject) => (stop = () => reject(new ModuleCancelled()))),
    cancel: () => stop(),
  }));
  const store = createStore();
  const task = { key: "k", request: {} as never };
  const first = store.set(calculateSandwichAtom, task);
  store.set(cancelOutdatedSandwichAtom);
  await first;
  expect(store.get(sandwichRunAtom)).toBeNull();
  expect(store.get(sandwichFailureAtom)).toMatchObject({ key: "k", outdated: 0 });

  const second = store.set(calculateSandwichAtom, task);
  store.get(sandwichRunAtom)!.cancel();
  await second;
  expect(store.get(sandwichFailureAtom)!.outdated).toBeUndefined();
});
