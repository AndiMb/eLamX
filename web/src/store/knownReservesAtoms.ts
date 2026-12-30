// The ply results of a laminate with the reserves that cannot be determined
// marked as such - see lib/knownReserves - and with the middles of the plies
// where those were asked for.
import { atom } from "jotai";
import { atomFamily } from "jotai-family";
import { selectAtom } from "jotai/utils";
import equal from "fast-deep-equal";
import { knownReserves, type KnownReserves } from "../lib/knownReserves";
import { layerContributionsFamily, layerResultsFamily } from "./derivedAtoms";
import { withMiddlesFamily } from "./detailAtoms";
import { materialsAtom } from "./materialsAtoms";

/** The materials by id, for looking a ply's one up. */
export const materialsByIdAtom = atom((get) => Object.fromEntries(get(materialsAtom).map((m) => [m.id, m])));

export const knownReservesFamily = atomFamily((laminateId: string) =>
  atom((get): KnownReserves | null => {
    const layers = get(layerResultsFamily(laminateId));
    const plies = get(layerContributionsFamily(laminateId));
    return layers && plies ? knownReserves(get(withMiddlesFamily(laminateId)).add(layers), plies, get(materialsByIdAtom)) : null;
  }),
);

const NONE: string[] = [];

/** Materials of a laminate without a strength their criteria need - for the
 *  calculations whose result has no plies to look at. */
export const missingStrengthsFamily = atomFamily((laminateId: string) =>
  selectAtom(knownReservesFamily(laminateId), (known) => known?.missing ?? NONE, equal),
);
