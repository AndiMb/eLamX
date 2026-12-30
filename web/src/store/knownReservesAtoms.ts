// The ply results of a laminate with the reserves that cannot be determined
// marked as such - see lib/knownReserves.
import { atom } from "jotai";
import { atomFamily } from "jotai-family";
import { knownReserves, type KnownReserves } from "../lib/knownReserves";
import { layerContributionsFamily, layerResultsFamily } from "./derivedAtoms";
import { materialsAtom } from "./materialsAtoms";

/** The materials by id, for looking a ply's one up. */
export const materialsByIdAtom = atom((get) => Object.fromEntries(get(materialsAtom).map((m) => [m.id, m])));

export const knownReservesFamily = atomFamily((laminateId: string) =>
  atom((get): KnownReserves | null => {
    const layers = get(layerResultsFamily(laminateId));
    const plies = get(layerContributionsFamily(laminateId));
    return layers && plies ? knownReserves(layers, plies, get(materialsByIdAtom)) : null;
  }),
);
