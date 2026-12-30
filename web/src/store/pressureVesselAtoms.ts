// Pressure-vessel state and results, one instance per laminate.
//
// Same shape as the other module families: the input persisted per laminate,
// the laminate itself read from laminateRequestFamily. No load case is
// involved - the vessel's load IS its pressure and radius, and the wall's
// curvature is prescribed rather than loaded.
import { projectStorage } from "../lib/projectStorage";
import { activeInputFamily, setDefaultInput } from "./analysisAtoms";
import { parseReserves } from "../lib/reserve";
import { atom } from "jotai";
import { atomFamily } from "jotai-family";
import { atomWithStorage, selectAtom } from "jotai/utils";
import equal from "fast-deep-equal";
import { loadableWithLastValue, staleOf } from "../lib/loadable";
import type { PressureVesselInputDto, PressureVesselResponse } from "../lib/types";
import { isTube } from "../lib/isTube";
import { elamx } from "../lib/wasm";
import { laminateRequestFamily } from "./derivedAtoms";

// Mirrors elamx-core's PressureVesselInput::default, which mirrors the Java
// field initialisers - except for the radius, where 1 mm is a placeholder
// rather than a vessel, and the pressure, which is for the user to enter.
// 200 mm is a tube someone might actually wind.
export function defaultPressureVesselInput(): PressureVesselInputDto {
  return {
    pressure: 0,
    radius: 200,
    radius_type: "Mean",
  };
}

const storage = projectStorage<PressureVesselInputDto>();

export const pressureVesselStorageKey = (laminateId: string) => `elamx.vessel.${laminateId}`;

export const pressureVesselBaseFamily = atomFamily((laminateId: string) =>
  atomWithStorage<PressureVesselInputDto>(
    pressureVesselStorageKey(laminateId),
    defaultPressureVesselInput(),
    storage,
    { getOnInit: true },
  ),
);

/** The input of the open analysis - see ./analysisAtoms. */
export const pressureVesselInputFamily = activeInputFamily("pressureVessel", pressureVesselBaseFamily, pressureVesselStorageKey);
setDefaultInput("pressureVessel", defaultPressureVesselInput);

export const pressureVesselResponseFamily = atomFamily((laminateId: string) =>
  atom<Promise<PressureVesselResponse | null>>(async (get) => {
    const { laminate, materials } = get(laminateRequestFamily(laminateId));
    const input = get(pressureVesselInputFamily(laminateId));
    // A tube is a calculation of its own: `tubeDetail`.
    if (isTube(input)) return null;
    const json = await elamx.compute_pressure_vessel(
      JSON.stringify({ laminate, materials, input }),
      laminateId,
    );
    return parseReserves<PressureVesselResponse>(json);
  }),
);

export const loadablePressureVesselFamily = atomFamily((laminateId: string) =>
  loadableWithLastValue(pressureVesselResponseFamily(laminateId)),
);

function selectFromResult<T>(laminateId: string, selector: (r: PressureVesselResponse) => T) {
  return selectAtom(
    loadablePressureVesselFamily(laminateId),
    (state) => (state.state === "hasData" && state.data ? selector(state.data) : null),
    equal,
  );
}

/** The headline numbers: what the wall carries and how far it moves. */
export const pressureVesselSummaryFamily = atomFamily((laminateId: string) =>
  selectFromResult(laminateId, (r) => ({
    meanRadius: r.mean_radius,
    axialFlow: r.loads.n_x,
    hoopFlow: r.loads.n_y,
    axialStrain: r.strains.epsilon_x,
    hoopStrain: r.strains.epsilon_y,
  })),
);

export const pressureVesselLayersFamily = atomFamily((laminateId: string) =>
  selectFromResult(laminateId, (r) => r.layer_results),
);

/** Whether the result shown is from before the last change. */
export const pressureVesselStaleFamily = atomFamily((laminateId: string) => staleOf(loadablePressureVesselFamily(laminateId)));

export const pressureVesselErrorFamily = atomFamily((laminateId: string) =>
  selectAtom(loadablePressureVesselFamily(laminateId), (state) =>
    state.state === "hasError" ? String(state.error) : null,
  ),
);
