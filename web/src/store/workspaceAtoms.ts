// Where the user is and what a laminate has attached to it.
//
// eLamX hangs a laminate's calculations under it in the tree, and only those
// it has. The registry knows every calculation there could be; what is
// attached is the ones with a stored input - the same question the saved file
// asks (see `hasStoredInput`), so the tree and the file never disagree.
import { atom } from "jotai";
import { atomWithStorage, createJSONStorage } from "jotai/utils";
import { atomFamily } from "jotai-family";
import type { ModuleType } from "../lib/moduleRegistry";
import { exampleLaminateConfig, laminateConfigFamily, laminateIdsAtom, laminateStorageKey } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";
import { hasStoredInput } from "./projectAtoms";
import { analysesOf, CARRIED_KINDS } from "./analysisAtoms";
import { LISTED_KINDS } from "./analyses";
import { DEFAULT_LAMINATE_ID, DEFAULT_MATERIAL_ID } from "../lib/constants";

/** The kinds of calculation a laminate can have any number of, in eLamX's
 *  toolbar order. `clt` is not among them: its inputs are the laminate's load
 *  cases, and a laminate always has one. */
const LAMINATE_KINDS: readonly ModuleType[] = [
  ...CARRIED_KINDS,
  ...LISTED_KINDS.filter((kind) => kind.scope === "laminate").map((kind) => kind.id),
];

/** One calculation in the tree. Its name is empty until it is given one, and
 *  the module's own stands in. */
export interface CalculationEntry {
  kind: ModuleType;
  index: number;
  name: string;
}

/** The calculations a laminate has, beside its load cases. */
export const laminateCalculationsFamily = atomFamily((laminateId: string) =>
  atom((get): CalculationEntry[] =>
    LAMINATE_KINDS.flatMap((kind) => get(analysesOf(kind, laminateId)).map(({ name }, index) => ({ kind, index, name }))),
  ),
);

/** How many calculations of a file this version keeps but does not know. */
export const hiddenCalculationsFamily = atomFamily((laminateId: string) =>
  atom((get) => get(laminateConfigFamily(laminateId)).carryOver?.unsupportedModules?.length ?? 0),
);

/** The laminate and page last looked at, so that a start and the bottom bar
 *  lead back to the work and not to a list. */
export interface Place {
  laminateId: string;
  moduleId: ModuleType;
}

const placeStorage = createJSONStorage<Place | null>(() => localStorage);
const storedPlaceAtom = atomWithStorage<Place | null>("elamx.lastPlace", null, placeStorage, { getOnInit: true });

/** The stored place, or the first laminate's calculation when the stored one
 *  is gone; null in a project without laminates. */
export const placeAtom = atom(
  (get): Place | null => {
    const ids = get(laminateIdsAtom);
    const stored = get(storedPlaceAtom);
    if (stored && ids.includes(stored.laminateId)) return stored;
    return ids.length > 0 ? { laminateId: ids[0], moduleId: "clt" } : null;
  },
  (get, set, next: Place) => {
    const stored = get(storedPlaceAtom);
    if (stored?.laminateId === next.laminateId && stored.moduleId === next.moduleId) return;
    set(storedPlaceAtom, next);
  },
);

const startedStorage = createJSONStorage<boolean>(() => localStorage);

/** Whether someone has worked here before. A browser that holds a project
 *  from an earlier version counts, so nobody's work is taken for a start. */
export const startedAtom = atomWithStorage<boolean>("elamx.started", false, startedStorage, { getOnInit: true });

/** Puts the worked example into an untouched first session.
 *
 *  Only there: with anything of a project in storage this does nothing, or an
 *  update would overwrite the laminate someone left here. */
export const seedExampleAtom = atom(null, (get, set) => {
  if (get(startedAtom)) return;
  if (["elamx.laminateIds", "elamx.materials", laminateStorageKey(DEFAULT_LAMINATE_ID)].some(hasStoredInput)) {
    set(startedAtom, true);
    return;
  }
  if (!get(materialsAtom).some((m) => m.id === DEFAULT_MATERIAL_ID)) return;
  set(laminateConfigFamily(DEFAULT_LAMINATE_ID), exampleLaminateConfig(DEFAULT_LAMINATE_ID, DEFAULT_MATERIAL_ID));
});
