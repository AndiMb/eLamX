// The results of the detail calculations, one per laminate - or one for the
// project, under the id "".
//
// All of them go the same way: a request made of the laminate and an input, a
// call into the core, a result that stays while the next one is on its way.
import { atom, type Atom, type Getter } from "jotai";
import { atomFamily } from "jotai-family";
import { withMiddles } from "../lib/plyMiddles";
import { isTube } from "../lib/isTube";
import { loadableWithLastValue, staleOf, type Loadable } from "../lib/loadable";
import { parseReserves } from "../lib/reserve";
import { elamx } from "../lib/wasm";
import type { BoltedJointResult } from "../lib/generated/BoltedJointResult";
import type { BondedJointResult } from "../lib/generated/BondedJointResult";
import type { CornerResult } from "../lib/generated/CornerResult";
import type { CouponResult } from "../lib/generated/CouponResult";
import type { InterlaminarResult } from "../lib/generated/InterlaminarResult";
import type { LayerResultDto } from "../lib/types";
import type { LoadCasesResult } from "../lib/generated/LoadCasesResult";
import type { NotchResult } from "../lib/generated/NotchResult";
import type { ProfileResult } from "../lib/generated/ProfileResult";
import type { StrengthResult } from "../lib/generated/StrengthResult";
import type { TubeResult } from "../lib/generated/TubeResult";
import { boltedJointKind } from "./analyses/boltedJoint";
import { bondedJointKind } from "./analyses/bondedJoint";
import { profileKind } from "./analyses/profile";
import { testEvaluationKind } from "./analyses/testEvaluation";
import { listedInputFamily } from "./analysisAtoms";
import { cutoutInputFamily } from "./cutoutAtoms";
import { buildCltRequest, laminateDtoOf } from "./derivedAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, laminateExistsFamily, loadCasesOf, type LoadCase } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";
import { pressureVesselInputFamily } from "./pressureVesselAtoms";
import { springInInputFamily } from "./springInAtoms";

export interface Detail<T> {
  /** The request, or null while there is nothing to calculate. */
  request: (id: string) => Atom<string | null>;
  result: (id: string) => Atom<Loadable<T | null>>;
  stale: (id: string) => Atom<boolean>;
}

function detail<T>(run: (request: string, slot: string) => Promise<string>, build: (get: Getter, id: string) => object | null): Detail<T> {
  // As text: jotai compares it, so nothing runs again for a request that says
  // the same.
  const request = atomFamily((id: string) =>
    atom((get) => {
      const made = build(get, id);
      return made && JSON.stringify(made);
    }),
  );
  const response = atomFamily((id: string) =>
    atom(async (get): Promise<T | null> => {
      const asked = get(request(id));
      return asked === null ? null : parseReserves<T>(await run(asked, id));
    }),
  );
  const result = atomFamily((id: string) => loadableWithLastValue(response(id)));
  const stale = atomFamily((id: string) => staleOf(result(id)));
  return { request, result, stale };
}

/** A laminate as the core takes it, without the names no result needs. */
function laminateOf(get: Getter, id: string) {
  const named = laminateDtoOf(get(laminateConfigFamily(id)));
  return { ...named, name: "", layers: named.layers.map((layer) => ({ ...layer, name: "" })) };
}

/** The laminate, a second one if the project has it, and their materials.
 *  These keep their names: messages about them say which one is meant. */
export function laminatesRequest(get: Getter, id: string, second?: string | null) {
  const laminate = laminateOf(get, id);
  const other = second && get(laminateExistsFamily(second)) ? laminateOf(get, second) : null;
  const used = new Set([laminate, other].flatMap((l) => l?.layers.map((layer) => layer.material_id) ?? []));
  const materials = Object.fromEntries(get(materialsAtom).filter((m) => used.has(m.id)).map((m) => [m.id, m]));
  return { laminate, other, materials };
}

export const boltedJointInputFamily = listedInputFamily(boltedJointKind);
export const boltedJointDetail = detail<BoltedJointResult>(elamx.compute_bolted_joint, (get, id) => {
  const input = get(boltedJointInputFamily(id));
  const { laminate, other: partner, materials } = laminatesRequest(get, id, input.partner.kind === "laminate" ? input.partner.uuid : null);
  return { laminate, partner, materials, input };
});

export const bondedJointInputFamily = listedInputFamily(bondedJointKind);
export const bondedJointDetail = detail<BondedJointResult>(elamx.compute_bonded_joint, (get, id) => {
  const input = get(bondedJointInputFamily(id));
  const { laminate, other: partner, materials } = laminatesRequest(get, id, input.partner);
  return { laminate, partner, materials, input };
});

export const profileInputFamily = listedInputFamily(profileKind);
export const profileDetail = detail<ProfileResult>(elamx.compute_profile, (get, id) => {
  const input = get(profileInputFamily(id));
  const { laminate, other: flange, materials } = laminatesRequest(get, id, input.flange);
  return { laminate, flange, materials, input };
});

export const couponInputFamily = listedInputFamily(testEvaluationKind);
export const couponDetail = detail<CouponResult>(elamx.compute_coupon_test, (get, id) => {
  const input = get(couponInputFamily(id));
  return input.values.trim() === "" ? null : { input };
});

/** Only once somebody has given the strength it needs. */
export const notchDetail = detail<NotchResult>(elamx.compute_notch, (get, id) => {
  const input = get(cutoutInputFamily(id));
  if (!input.notch) return null;
  const { laminate, materials } = laminatesRequest(get, id);
  return { laminate, materials, input };
});

export const tubeDetail = detail<TubeResult>(elamx.compute_tube, (get, id) => {
  const input = get(pressureVesselInputFamily(id));
  if (!isTube(input)) return null;
  const { laminate, materials } = laminatesRequest(get, id);
  return { laminate, materials, input };
});

export const cornerDetail = detail<CornerResult>(elamx.compute_corner_unfolding, (get, id) => {
  const input = get(springInInputFamily(id));
  if (!input.opening_moment) return null;
  const { laminate, materials } = laminatesRequest(get, id);
  return { laminate, materials, input };
});

const NO_FORCES = { q_x: 0, q_y: 0 };

export const shearDetail = detail<InterlaminarResult>(elamx.compute_interlaminar_shear, (get, id) => {
  const { transverse } = get(activeLoadCaseFamily(id));
  if (!transverse) return null;
  const { laminate, materials } = laminatesRequest(get, id);
  return { laminate, materials, input: transverse };
});

/** A load case as `compute_strength` takes it. */
export function strengthCase(request: Pick<ReturnType<typeof laminatesRequest>, "laminate" | "materials">, loadCase: LoadCase) {
  const { loads, strains, use_strain } = buildCltRequest(request.laminate, request.materials, loadCase);
  return {
    name: loadCase.name,
    loads,
    strains,
    use_strain,
    keep_hygrothermal_constant: loadCase.keepHygrothermalConstant ?? false,
    transverse: loadCase.transverse ?? NO_FORCES,
  };
}

/** The open load case with the middle of every ply. */
export const strengthDetail = detail<StrengthResult>(elamx.compute_strength, (get, id) => {
  const request = laminatesRequest(get, id);
  return { laminate: request.laminate, materials: request.materials, input: strengthCase(request, get(activeLoadCaseFamily(id))) };
});

/** Whether the middles of the plies were asked for: a request of its own, and
 *  only then. The table of the plies has the switch, the head answers for it. */
export const plyMiddleFamily = atomFamily((_laminateId: string) => atom(false));

/** Adds the middles to the plies, once they are there (`checked`); `pending`
 *  until then. A calculation that failed leaves the plies as they were. */
export const withMiddlesFamily = atomFamily((laminateId: string) =>
  atom((get) => {
    if (!get(plyMiddleFamily(laminateId))) return { add: <T extends LayerResultDto>(layers: T[]) => layers, checked: false, pending: false };
    const state = get(strengthDetail.result(laminateId));
    const middles = state.state === "hasData" ? state.data?.layers : undefined;
    return {
      add: <T extends LayerResultDto>(layers: T[]) => (middles ? withMiddles(layers, middles) : layers),
      checked: !!middles,
      pending: state.state === "loading" || get(strengthDetail.stale(laminateId)),
    };
  }),
);

export const loadCasesDetail = detail<LoadCasesResult>(elamx.compute_load_cases, (get, id) => {
  const request = laminatesRequest(get, id);
  const cases = loadCasesOf(get(laminateConfigFamily(id)));
  return { laminate: request.laminate, materials: request.materials, cases: cases.map((c) => strengthCase(request, c)) };
});
