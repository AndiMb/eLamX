// Sandwich panels and drapings: their definitions, which are the project's.
//
// A sandwich refers to one or two laminates and a draping to none, so both stand
// beside the laminates rather than under one. eLamX 3.x keeps sandwiches in a
// section of its own and does not store drapings, which therefore go into the
// file's `<webExtension>`. Results are not kept here: lib/modules/client.ts works
// them out from these.

import { atomWithStorage, createJSONStorage } from "jotai/utils";
import type { NamedSandwich } from "../lib/generated/NamedSandwich";
import type { SavedDraping } from "../lib/generated/SavedDraping";

/** A sandwich of this session. The file has no id for it, only the name. */
export type SandwichDef = NamedSandwich & { id: string };

export const SANDWICHES_STORAGE_KEY = "elamx.sandwiches";
export const DRAPINGS_STORAGE_KEY = "elamx.drapings";

export const sandwichesAtom = atomWithStorage<SandwichDef[]>(
  SANDWICHES_STORAGE_KEY,
  [],
  createJSONStorage<SandwichDef[]>(() => localStorage),
  { getOnInit: true },
);

export const drapingsAtom = atomWithStorage<SavedDraping[]>(
  DRAPINGS_STORAGE_KEY,
  [],
  createJSONStorage<SavedDraping[]>(() => localStorage),
  { getOnInit: true },
);
