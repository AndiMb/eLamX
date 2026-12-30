// What the open load case of a laminate comes to: the verdict, and the ply
// results with the reserves that cannot be determined marked as such - see
// lib/strengthVerdict and lib/knownReserves.
import { atom } from "jotai";
import { atomFamily } from "jotai-family";
import { selectAtom } from "jotai/utils";
import equal from "fast-deep-equal";
import { knownReserves, type KnownReserves } from "../lib/knownReserves";
import { shownPlaces } from "../lib/plyMiddles";
import { strengthVerdict, type StrengthVerdict } from "../lib/strengthVerdict";
import { loadableVariantFamily, strengthResultFamily, variantKey } from "./derivedAtoms";
import { laminateConfigFamily, loadCasesOf, type LoadCase } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";

/** The materials by id, for looking a ply's one up. */
export const materialsByIdAtom = atom((get) => Object.fromEntries(get(materialsAtom).map((m) => [m.id, m])));

export const strengthVerdictFamily = atomFamily((laminateId: string) =>
  atom((get): StrengthVerdict | null => {
    const result = get(strengthResultFamily(laminateId));
    return result && strengthVerdict(result, get(materialsByIdAtom));
  }),
);

export interface CaseVerdict {
  loadCase: LoadCase;
  /** Null while it is calculated, and where there is an error. */
  verdict: StrengthVerdict | null;
  /** The smallest reserve factor of the shear between the plies alone. */
  shear: number | null;
  error: string | null;
}

/** The verdict of every load case of a laminate. */
export const caseVerdictsFamily = atomFamily((laminateId: string) =>
  atom((get): CaseVerdict[] =>
    loadCasesOf(get(laminateConfigFamily(laminateId))).map((loadCase) => {
      const state = get(loadableVariantFamily(variantKey(laminateId, loadCase.id)));
      const result = state.state === "hasData" ? state.data : null;
      const between = (result?.interlaminar?.plies ?? []).flatMap((ply) => ply.reserve_factor ?? []);
      return {
        loadCase,
        verdict: result && strengthVerdict(result, get(materialsByIdAtom)),
        shear: between.length > 0 ? Math.min(...between) : null,
        error: state.state === "hasError" ? (state.error instanceof Error ? state.error.message : String(state.error)) : null,
      };
    }),
  ),
);

/** Whether the table and the charts of the plies show their middles. What
 *  counts does not depend on it. */
export const plyMiddleFamily = atomFamily((_laminateId: string) => atom(false));

export const knownReservesFamily = atomFamily((laminateId: string) =>
  atom((get): KnownReserves | null => {
    const result = get(strengthResultFamily(laminateId));
    const verdict = get(strengthVerdictFamily(laminateId));
    if (!result || !verdict) return null;
    const { layers, missing } = knownReserves(result.layer_results, result.layer_contributions, get(materialsByIdAtom));
    return { layers: shownPlaces(layers, verdict, get(plyMiddleFamily(laminateId))), missing };
  }),
);

const NONE: string[] = [];

/** Materials of a laminate without a strength their criteria need - for the
 *  calculations whose result has no plies to look at. */
export const missingStrengthsFamily = atomFamily((laminateId: string) =>
  selectAtom(knownReservesFamily(laminateId), (known) => known?.missing ?? NONE, equal),
);
