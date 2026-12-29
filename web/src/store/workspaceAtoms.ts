// Where the user is and what a laminate has attached to it.
//
// eLamX hangs a laminate's calculations under it in the tree, and only those
// it has. The registry knows every calculation there could be; what is
// attached is the ones with a stored input - the same question the saved file
// asks (see `hasStoredInput`), so the tree and the file never disagree.
import { atom, type Atom } from "jotai";
import { atomWithStorage, createJSONStorage, RESET } from "jotai/utils";
import { atomFamily } from "jotai-family";
import type { ModuleType } from "../lib/moduleRegistry";
import { exampleLaminateConfig, laminateConfigFamily, laminateIdsAtom, laminateStorageKey } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";
import { hasStoredInput } from "./projectAtoms";
import { bucklingInputFamily, bucklingStorageKey } from "./bucklingAtoms";
import { cutoutInputFamily, cutoutStorageKey } from "./cutoutAtoms";
import { deformationInputFamily, deformationStorageKey } from "./deformationAtoms";
import { lastPlyFailureInputFamily, lastPlyFailureStorageKey } from "./lastPlyFailureAtoms";
import { pressureVesselInputFamily, pressureVesselStorageKey } from "./pressureVesselAtoms";
import { springInInputFamily, springInStorageKey } from "./springInAtoms";
import { vibrationInputFamily, vibrationStorageKey } from "./vibrationAtoms";
import { DEFAULT_LAMINATE_ID, DEFAULT_MATERIAL_ID } from "../lib/constants";

/** The calculations with an input of their own, in eLamX's toolbar order.
 *  `clt` is not among them: its inputs are the laminate's load cases, and a
 *  laminate always has one. */
const ATTACHABLE = {
  lastPlyFailure: { family: lastPlyFailureInputFamily, key: lastPlyFailureStorageKey },
  buckling: { family: bucklingInputFamily, key: bucklingStorageKey },
  deformation: { family: deformationInputFamily, key: deformationStorageKey },
  vibration: { family: vibrationInputFamily, key: vibrationStorageKey },
  cutout: { family: cutoutInputFamily, key: cutoutStorageKey },
  pressureVessel: { family: pressureVesselInputFamily, key: pressureVesselStorageKey },
  springIn: { family: springInInputFamily, key: springInStorageKey },
} as const;

export type AttachableModule = keyof typeof ATTACHABLE;
export const ATTACHABLE_MODULES = Object.keys(ATTACHABLE) as AttachableModule[];

export function isAttachable(id: ModuleType): id is AttachableModule {
  return id in ATTACHABLE;
}

/** The calculations a laminate has, beside its load cases. */
export const attachedModulesFamily = atomFamily((laminateId: string) =>
  atom((get): AttachableModule[] =>
    ATTACHABLE_MODULES.filter((id) => {
      // Read for the subscription alone: storage cannot be subscribed to, and
      // every way an input appears or goes also changes its atom.
      get(ATTACHABLE[id].family(laminateId) as Atom<unknown>);
      return hasStoredInput(ATTACHABLE[id].key(laminateId));
    }),
  ),
);

/** Attaches a calculation with its current - at first the default - input. */
export const attachModuleAtom = atom(
  null,
  (get, set, { laminateId, moduleId }: { laminateId: string; moduleId: AttachableModule }) => {
    if (hasStoredInput(ATTACHABLE[moduleId].key(laminateId))) return;
    // One generic write for seven input types; each family gets its own value
    // back. A copy, so that the atom sees a change and tells the tree.
    const family = ATTACHABLE[moduleId].family as unknown as typeof bucklingInputFamily;
    set(family(laminateId), { ...get(family(laminateId)) });
  },
);

export const detachModuleAtom = atom(
  null,
  (_get, set, { laminateId, moduleId }: { laminateId: string; moduleId: AttachableModule }) => {
    const family = ATTACHABLE[moduleId].family as unknown as typeof bucklingInputFamily;
    set(family(laminateId), RESET);
  },
);

/** How many calculations of a file this version keeps but does not show: it
 *  holds one of each kind per laminate where eLamX allows several. */
export const hiddenCalculationsFamily = atomFamily((laminateId: string) =>
  atom((get) => {
    const carried = get(laminateConfigFamily(laminateId)).carryOver;
    if (!carried) return 0;
    return [
      carried.extraBucklings,
      carried.extraLastPlyFailures,
      carried.extraPressureVessels,
      carried.extraDeformations,
      carried.extraVibrations,
      carried.extraSpringIns,
      carried.extraCutouts,
      carried.unsupportedModules,
    ].reduce((sum, list) => sum + (list?.length ?? 0), 0);
  }),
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
