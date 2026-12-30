import { atom, type Atom } from "jotai";
import { unwrap } from "jotai/utils";

export type Loadable<T> =
  | { state: "loading" }
  | { state: "hasData"; data: T; /** From the input before: a new result is on its way. */ stale?: true }
  | { state: "hasError"; error: unknown };

interface Settled<T> {
  data: T;
  stale: boolean;
}

/**
 * A small userland replacement for jotai's own (deprecated) `loadable()`.
 * jotai's version wraps `unwrap` with a fixed `() => LOADING` fallback, so it
 * reports "loading" again on every recompute, even when a previous value is
 * already on screen. This version's fallback re-uses the last resolved value
 * while a new one is in flight, so live recompute (a value changing on every
 * keystroke) doesn't blank already-visible results between renders. It is
 * marked `stale` then, for whatever may only be said about the current input.
 */
export function loadableWithLastValue<T>(sourceAtom: Atom<Promise<T>>): Atom<Loadable<T>> {
  const settled = atom(async (get): Promise<Settled<T>> => ({ data: await get(sourceAtom), stale: false }));
  const unwrapped = unwrap(settled, (prev) => (prev ? { ...prev, stale: true } : undefined));
  return atom((get) => {
    try {
      const value = get(unwrapped);
      if (!value) return { state: "loading" };
      return value.stale ? { state: "hasData", data: value.data, stale: true } : { state: "hasData", data: value.data };
    } catch (error) {
      return { state: "hasError", error };
    }
  });
}

/** Whether what is shown belongs to an input that is no longer the current
 *  one - as an atom, for a result line. */
export function staleOf(loadable: Atom<Loadable<unknown>>): Atom<boolean> {
  return atom((get) => {
    const state = get(loadable);
    return state.state === "loading" || (state.state === "hasData" && state.stale === true);
  });
}
