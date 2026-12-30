// Sandwiches are calculated on demand: they take seconds, or a minute.
//
// What was calculated is kept under its request, not under a page. So a page that
// is left while it calculates finds the result when it is opened again, and to
// undo a change brings back its result.
import { atom, type Getter } from "jotai";
import { atomFamily } from "jotai-family";
import type { SandwichPanel } from "../lib/generated/SandwichPanel";
import type { SandwichRequest } from "../lib/generated/SandwichRequest";
import { ModuleCancelled, sandwichClient } from "../lib/modules/client";
import type { SandwichData } from "../lib/modules/protocol";
import { sandwichRequest, type RequestProblem } from "../lib/sandwich/request";
import { listedInputFamily } from "./analysisAtoms";
import { sandwichKind } from "./analyses/sandwich";
import { laminateRequestFamily } from "./derivedAtoms";
import { laminateIdsAtom } from "./laminateAtoms";

export const sandwichInputFamily = listedInputFamily(sandwichKind);

export interface SandwichTask {
  key: string;
  request: SandwichRequest;
}

export function taskOf(get: Getter, panel: SandwichPanel): SandwichTask | { problem: RequestProblem } {
  const ids = get(laminateIdsAtom);
  const built = sandwichRequest(panel, (id) => (ids.includes(id) ? get(laminateRequestFamily(id)) : null));
  return "problem" in built ? built : { request: built.request, key: JSON.stringify(built.request) };
}

/** The task of the sandwich that is open. */
export const sandwichTaskFamily = atomFamily((ownerId: string) => atom((get) => taskOf(get, get(sandwichInputFamily(ownerId)))));

export interface SandwichRun {
  key: string;
  /** 0 to 1. */
  done: number;
  cancel: () => void;
}

export interface SandwichResult extends SandwichTask {
  data: SandwichData;
}

/** So many results are kept: to go back and forth between a few variants. */
const KEPT = 4;

/** There is one at a time: two would share the memory. */
export const sandwichRunAtom = atom<SandwichRun | null>(null);
export const sandwichResultsAtom = atom<readonly SandwichResult[]>([]);
/** Why the last run gave no result. */
export const sandwichFailureAtom = atom<{ key: string; error: unknown } | null>(null);

export const calculateSandwichAtom = atom(null, async (get, set, task: SandwichTask) => {
  if (get(sandwichRunAtom)) return;
  set(sandwichFailureAtom, null);
  const { promise, cancel } = sandwichClient.run("sandwich", [task.request], {
    onProgress: (done) => set(sandwichRunAtom, (run) => run && { ...run, done }),
  });
  set(sandwichRunAtom, { key: task.key, done: 0, cancel });
  try {
    const data = await promise;
    set(sandwichResultsAtom, (all) => [{ ...task, data }, ...all.filter((r) => r.key !== task.key)].slice(0, KEPT));
  } catch (error) {
    set(sandwichFailureAtom, { key: task.key, error });
  } finally {
    set(sandwichRunAtom, null);
  }
});

export const wasCancelled = (error: unknown) => error instanceof ModuleCancelled;
