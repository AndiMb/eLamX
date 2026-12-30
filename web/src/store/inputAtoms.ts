import { atom } from "jotai";

// How many number fields on the page hold a text that is not a number. What
// is calculated then belongs to the value from before the typing, so no result
// line may give a verdict on it (ResultLine.tsx).

const countAtom = atom(0);

export const hasInvalidInputAtom = atom((get) => get(countAtom) > 0);

/** Called by a field while it is invalid; returns what takes it back. */
export const reportInvalidInputAtom = atom(null, (_get, set) => {
  set(countAtom, (n) => n + 1);
  return () => set(countAtom, (n) => n - 1);
});
