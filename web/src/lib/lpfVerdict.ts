// What a last-ply-failure run lets one say, and reading it out of the core's
// JSON.
import { knownReserves } from "./knownReserves";
import { criticalLayerIndex, governingSurface } from "./failureMetric";
import { LOAD_FIELDS } from "./constants";
import { parseReserves } from "./reserve";
import {
  DEFAULT_ADDITIONAL_VALUES,
  type LastPlyFailureResponse,
  type LayerContributionDto,
  type LoadsDto,
  type MaterialDto,
} from "./types";

type RawIteration = LastPlyFailureResponse["iterations"][number];

/** JSON writes infinity and "not a number" alike as `null`, which counts as 0
 *  in a comparison. An iteration in which nothing is damaged has an infinite
 *  reserve; any other one without a number has none. */
export function parseLastPlyFailure(json: string): LastPlyFailureResponse {
  const response = parseReserves<LastPlyFailureResponse>(json);
  const restored = (value: number | null, iteration: RawIteration | undefined): number =>
    value ?? (iteration?.failure_type === "Undamaged" ? Infinity : NaN);
  const iterations = response.iterations.map((it) => ({ ...it, reserve_factor: restored(it.reserve_factor, it) }));
  const event = (e: LastPlyFailureResponse["exceedance_factor"]) =>
    e && { ...e, reserve_factor: restored(e.reserve_factor, response.iterations[e.iteration]) };
  return {
    ...response,
    iterations,
    first_fibre_failure: event(response.first_fibre_failure),
    first_matrix_failure: event(response.first_matrix_failure),
    first_epsilon: event(response.first_epsilon),
    exceedance_factor: event(response.exceedance_factor),
  };
}

export type LpfVerdict =
  | { state: "unloaded" | "notANumber" }
  | { state: "missingStrengths"; materialIds: string[] }
  | {
      /** No ply fails; the first one does but the rest carries the load; the
       *  laminate fails. */
      state: "holds" | "firstPly" | "fails";
      first: number;
      last: number;
      layerNumber: number;
      failureName: string;
    };

/** Materials without the strengths this analysis needs. It computes with the
 *  criteria's default parameters, so those are what counts here - not the ones
 *  stored with the material. */
export function lpfMissingStrengths(
  iterations: LastPlyFailureResponse["iterations"],
  plies: readonly Pick<LayerContributionDto, "material_id">[],
  materials: Record<string, MaterialDto>,
): string[] {
  const used = Object.fromEntries(
    Object.entries(materials).map(([id, m]) => [id, { ...m, additional_values: DEFAULT_ADDITIONAL_VALUES }]),
  );
  return iterations.length > 0 ? knownReserves(iterations[0].layer_results, plies, used).missing : [];
}

export function lpfVerdict(
  response: LastPlyFailureResponse,
  loads: LoadsDto,
  plies: readonly Pick<LayerContributionDto, "material_id">[],
  materials: Record<string, MaterialDto>,
): LpfVerdict {
  if (LOAD_FIELDS.every((field) => loads[field] === 0)) return { state: "unloaded" };
  const { iterations } = response;
  const materialIds = lpfMissingStrengths(iterations, plies, materials);
  if (materialIds.length > 0) return { state: "missingStrengths", materialIds };

  const last = response.exceedance_factor?.reserve_factor ?? NaN;
  const noNumber = iterations.some(
    (it) =>
      Number.isNaN(it.reserve_factor) ||
      it.layer_results.some((l) =>
        [l, ...l.by_criterion].some(
          (r) => Number.isNaN(r.rr_lower.minimal_reserve_factor) || Number.isNaN(r.rr_upper.minimal_reserve_factor),
        ),
      ),
  );
  if (iterations.length === 0 || noNumber || Number.isNaN(last)) return { state: "notANumber" };
  if (last === Infinity) return { state: "unloaded" };

  // The reported factor of an inter-fibre failure carries j_A. A factor above
  // one would lift it over what the plies hold, so the plies decide with it.
  const start = iterations[0];
  const critical = governingSurface(start.layer_results[criticalLayerIndex(start.layer_results)]);
  const first = Math.min(start.reserve_factor, critical.rf.minimal_reserve_factor);
  return {
    state: first >= 1 ? "holds" : last >= 1 ? "firstPly" : "fails",
    first,
    last,
    layerNumber: start.layer_number,
    failureName: start.failure_name,
  };
}
