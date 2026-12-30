import { atomWithStorage, createJSONStorage } from "jotai/utils";
import type { ModuleType } from "../lib/moduleRegistry";

/** The laminate and page last looked at, so that a start and the bottom bar
 *  lead back to the work and not to a list. */
export interface Place {
  laminateId: string;
  moduleId: ModuleType;
}

/** As stored: the laminate may be gone. `placeAtom` in ./workspaceAtoms is
 *  what to read. */
export const storedPlaceAtom = atomWithStorage<Place | null>(
  "elamx.lastPlace",
  null,
  createJSONStorage<Place | null>(() => localStorage),
  { getOnInit: true },
);
