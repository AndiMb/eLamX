// Last-ply-failure state and results, one instance per laminate.
//
// Same shape as bucklingAtoms: module-specific input in its own persisted
// family, the laminate itself read from laminateRequestFamily so the layup and
// materials stay a single source of truth.
import { projectStorage } from "../lib/projectStorage";
import { activeInputFamily, setDefaultInput } from "./analysisAtoms";
import { atom } from "jotai";
import { atomFamily } from "jotai-family";
import { atomWithStorage, selectAtom } from "jotai/utils";
import equal from "fast-deep-equal";
import { loadableWithLastValue, staleOf } from "../lib/loadable";
import { parseLastPlyFailure } from "../lib/lpfVerdict";
import { emptyLoads, type LastPlyFailureInputDto, type LastPlyFailureResponse } from "../lib/types";
import { elamx } from "../lib/wasm";
import { laminateRequestFamily } from "./derivedAtoms";
import { activeLoadCaseFamily, loadsOf } from "./laminateAtoms";

// The degradation parameters mirror elamx-core's LastPlyFailureInput::default,
// which in turn mirrors the Java LastPlyFailureInput field initialisers.
export function defaultLastPlyFailureInput(): LastPlyFailureInputDto {
  return {
    loads: emptyLoads(),
    degradation_factor: 0.000001,
    epsilon_crit: 0.003,
    j_a: 1.0,
    degrade_all_on_fibre_failure: true,
  };
}

const storage = projectStorage<LastPlyFailureInputDto>();

export const lastPlyFailureStorageKey = (laminateId: string) => `elamx.lpf.${laminateId}`;

export const lastPlyFailureBaseFamily = atomFamily((laminateId: string) =>
  atomWithStorage<LastPlyFailureInputDto>(
    lastPlyFailureStorageKey(laminateId),
    defaultLastPlyFailureInput(),
    storage,
    { getOnInit: true },
  ),
);

/** The input of the open analysis - see ./analysisAtoms. */
export const lastPlyFailureInputFamily = activeInputFamily("lastPlyFailure", lastPlyFailureBaseFamily, lastPlyFailureStorageKey);
/** A new one starts from the load the laminate is looked at with. */
setDefaultInput("lastPlyFailure", (get, laminateId) => {
  const loadCase = get(activeLoadCaseFamily(laminateId));
  return {
    ...defaultLastPlyFailureInput(),
    loads: loadsOf(loadCase) ?? emptyLoads(),
    ...(loadCase.keepHygrothermalConstant ? { keep_hygrothermal_constant: true } : {}),
  };
});

// Async for the same reason as the other calculation families: only the first
// wasm load actually awaits anything. The analysis itself is a loop of up to
// 2n CLT solves, which is cheap next to the buckling eigenvalue problem.
export const lastPlyFailureResponseFamily = atomFamily((laminateId: string) =>
  atom<Promise<LastPlyFailureResponse>>(async (get) => {
    const { laminate, materials } = get(laminateRequestFamily(laminateId));
    const input = get(lastPlyFailureInputFamily(laminateId));
    const json = await elamx.compute_last_ply_failure(
      JSON.stringify({ laminate, materials, input }),
      laminateId,
    );
    return parseLastPlyFailure(json);
  }),
);

export const loadableLastPlyFailureFamily = atomFamily((laminateId: string) =>
  loadableWithLastValue(lastPlyFailureResponseFamily(laminateId)),
);

function selectFromResult<T>(laminateId: string, selector: (r: LastPlyFailureResponse) => T) {
  return selectAtom(
    loadableLastPlyFailureFamily(laminateId),
    (state) => (state.state === "hasData" ? selector(state.data) : null),
    equal,
  );
}

/** The headline load factors, without the per-iteration detail. */
export const lastPlyFailureSummaryFamily = atomFamily((laminateId: string) =>
  selectFromResult(laminateId, (r) => ({
    firstFibreFailure: r.first_fibre_failure,
    firstMatrixFailure: r.first_matrix_failure,
    firstEpsilon: r.first_epsilon,
    exceedanceFactor: r.exceedance_factor,
    fibreBeforeMatrixFailure: r.fibre_before_matrix_failure,
    steps: r.iterations.length,
  })),
);

/** The degradation path, one row per step - the per-ply results stay out of
 *  this selector so a re-render of the table does not depend on them. */
export const lastPlyFailurePathFamily = atomFamily((laminateId: string) =>
  selectFromResult(laminateId, (r) =>
    r.iterations.map((iteration, index) => ({
      index,
      layerNumber: iteration.layer_number,
      reserveFactor: iteration.reserve_factor,
      failureName: iteration.failure_name,
      failureType: iteration.failure_type,
      /** The criterion that governed the step (F2.1). */
      criterionId: iteration.criterion_id,
      /** How many plies have lost their matrix / their fibres by this step. */
      matrixFailedCount: iteration.matrix_failed.filter(Boolean).length,
      fibreFailedCount: iteration.fibre_failed.filter(Boolean).length,
      plyCount: iteration.matrix_failed.length,
    })),
  ),
);

/** The plies of every iteration, computed with the stiffnesses it starts with. */
export const lastPlyFailurePliesFamily = atomFamily((laminateId: string) =>
  selectFromResult(laminateId, (r) => r.iterations.map((iteration) => iteration.layer_results)),
);

/** Whether the result shown is from before the last change. */
export const lastPlyFailureStaleFamily = atomFamily((laminateId: string) =>
  staleOf(loadableLastPlyFailureFamily(laminateId)),
);

export const lastPlyFailureErrorFamily = atomFamily((laminateId: string) =>
  selectAtom(loadableLastPlyFailureFamily(laminateId), (state) =>
    state.state === "hasError" ? String(state.error) : null,
  ),
);
