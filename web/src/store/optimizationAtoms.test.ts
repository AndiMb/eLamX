import { describe, expect, it, vi } from "vitest";
import { createStore } from "jotai";
import { materialsAtom } from "./materialsAtoms";
import {
  cancelOptimizationAtom,
  DEFAULT_BUDGET,
  defaultGeneticParameters,
  defaultOptimizationInput,
  optimizationInputAtom,
  optimizationStateAtom,
  optimizerAtom,
  runOptimizationAtom,
} from "./optimizationAtoms";
import { BatchCancelled, batchClient } from "../lib/batchClient";
import { defaultMaterial } from "../lib/constants";
import { elamx } from "../lib/wasm";
import { emptyLoads } from "../lib/types";

/** The default search, with a load to carry. */
const underTension = (materialId: string) => ({
  ...defaultOptimizationInput(materialId),
  constraints: [{ kind: "clt" as const, loads: { ...emptyLoads(), n_x: 1000 } }],
});

// The search runs on the batch worker now (in this thread under Node, on the
// same evaluator). What must not change is its answer.
describe("the optimisation on the batch worker", () => {
  it("answers exactly what the core's optimize answers", async () => {
    const store = createStore();
    const material = defaultMaterial();
    store.set(materialsAtom, [material]);
    store.set(optimizationInputAtom, underTension(material.id));
    store.set(optimizerAtom, "sequential");
    await store.set(runOptimizationAtom);
    const state = store.get(optimizationStateAtom);
    expect(state.status).toBe("done");
    const direct = JSON.parse(
      await elamx.optimize(
        JSON.stringify({
          materials: { [material.id]: material },
          input: { ...underTension(material.id), n_candidates: 10 },
          optimizer: "sequential",
          genetic: defaultGeneticParameters(),
          budget: DEFAULT_BUDGET,
        }),
      ),
    );
    expect(state.result).toEqual(direct);
  });

  it("keeps the best stack of a cancelled search that carries the loads", async () => {
    const store = createStore();
    const material = defaultMaterial();
    store.set(materialsAtom, [material]);
    store.set(optimizationInputAtom, underTension(material.id));
    const best = { angles: [0], symmetric: true, layer_count: 2, min_reserve_factor: 1.5, thickness: 0.25 };
    vi.spyOn(batchClient, "run").mockImplementationOnce((_job, callbacks) => {
      let cancel = () => {};
      const promise = new Promise<string>((_, reject) => (cancel = () => reject(new BatchCancelled())));
      const report = (state: object) => callbacks?.onState?.(JSON.stringify({ constraint_evaluations: 9, generation: null, layer_count: 2, ...state }));
      report({ checked_laminates: 7, best });
      return { promise, cancel };
    });
    const search = store.set(runOptimizationAtom);
    expect(store.get(optimizationStateAtom)).toMatchObject({ status: "running", progress: { checked_laminates: 7, best } });
    store.set(cancelOptimizationAtom);
    await search;
    expect(store.get(optimizationStateAtom)).toMatchObject({
      status: "cancelled",
      partial: true,
      result: { ...best, checked_laminates: 7 },
      outcome: { bound: null },
    });
  });

  it("does not pass an earlier answer off as the best of a cancelled search", async () => {
    const store = createStore();
    const material = defaultMaterial();
    store.set(materialsAtom, [material]);
    store.set(optimizationInputAtom, underTension(material.id));
    store.set(optimizerAtom, "sequential");
    await store.set(runOptimizationAtom);
    const first = store.get(optimizationStateAtom);
    const second = store.set(runOptimizationAtom);
    store.set(cancelOptimizationAtom);
    await second;
    expect(store.get(optimizationStateAtom)).toEqual({
      status: "cancelled",
      result: first.result,
      outcome: first.outcome,
      took: first.took,
    });
  });

  it("reports a search the core refuses as failed", async () => {
    const store = createStore();
    const material = defaultMaterial();
    store.set(materialsAtom, [material]);
    store.set(optimizationInputAtom, { ...underTension(material.id), angles: [] });
    await store.set(runOptimizationAtom);
    expect(store.get(optimizationStateAtom).status).toBe("failed");
  });
});
