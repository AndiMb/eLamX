// What may be said about the strength of a laminate, from one result: the
// smallest reserve factor of a load case, and where it is.
//
// This is the only place where that is decided, and every display goes by it -
// the result line, the report, the comparison, the studies, the list of all
// load cases, the raw data. It takes everything a load case is checked with:
// both surfaces and the middle of every ply, all its criteria at their load
// levels, and with transverse forces the shear between the plies.
//
// "Holds" is the one word here somebody might build on, so it is said last:
// only when every ply has strengths for every criterion it is checked with,
// and every criterion came to a number. A single certain failure is enough
// for the opposite.
import { criticalLayerIndex, governingSurface } from "./failureMetric";
import type { InterlaminarPly } from "./generated/InterlaminarPly";
import type { CltResponse, LayerContributionDto, LayerResultDto, MaterialDto } from "./types";

export type StrengthPlace = "upper" | "middle" | "lower" | "shear";

/** What a verdict is made from: the answer of `compute_clt`, or of another
 *  calculation as far as it has the plies. */
export interface StrengthResult extends Partial<Pick<CltResponse, "interlaminar" | "interlaminar_error">> {
  layer_results: readonly LayerResultDto[];
  layer_contributions: readonly Pick<LayerContributionDto, "material_id">[];
}

export type StrengthVerdict =
  | { state: "noPlies" }
  /** No criterion sees any stress: every reserve is infinite. */
  | { state: "unloaded" }
  /** Strengths that are zero, not a number or not there; `shear` if only those
   *  between the plies are. */
  | { state: "missingStrengths"; materialIds: string[]; shear?: true }
  /** Strengths are there, and a criterion still has no number. */
  | { state: "notANumber"; layerNumbers: number[] }
  /** There are transverse forces, and the shear could not be calculated. */
  | { state: "noShear" }
  /** `criterion`, `level` and `mode` are empty for the shear between the plies. */
  | { state: "holds" | "fails"; reserve: number; layerNumber: number; place: StrengthPlace; mode: string; criterion: string; level?: number };

const ALL = ["r_par_ten", "r_par_com", "r_nor_ten", "r_nor_com", "r_shear"] as const;

/** The strengths a criterion divides by, where it does not use all five. */
const NEEDED: Record<string, readonly (typeof ALL)[number][]> = {
  fibre_failure: ["r_par_ten", "r_par_com"],
  von_mises: ["r_par_ten", "r_par_com", "r_nor_ten", "r_nor_com"],
  tresca: ["r_par_ten", "r_par_com", "r_nor_ten", "r_nor_com"],
};
const STRAIN_LIMITS = ["max_strain.eps_x", "max_strain.eps_y", "max_strain.gamma_xy"];

/** Whether a material has what a criterion needs. */
export function hasStrengthsFor(material: MaterialDto, criterionId: string): boolean {
  const values =
    criterionId === "max_strain"
      ? STRAIN_LIMITS.map((key) => material.additional_values[key])
      : (NEEDED[criterionId] ?? ALL).map((key) => material[key]);
  return values.every((v) => Number.isFinite(v) && v > 0);
}

/** The criteria a ply is checked with. */
function criteriaOfPly(layer: LayerResultDto): string[] {
  return layer.by_criterion.length > 0 ? layer.by_criterion.map((c) => c.id) : [layer.governing_lower];
}

function hasNoNumber(layer: LayerResultDto): boolean {
  return [layer, ...layer.by_criterion].some(
    (r) => Number.isNaN(r.rr_lower.minimal_reserve_factor) || Number.isNaN(r.rr_upper.minimal_reserve_factor),
  ) || Number.isNaN(layer.middle?.rr.minimal_reserve_factor ?? 0);
}

/** The ply with the worst shear between the plies, as far as it is known. Of
 *  two that share the worst interface, the first. */
function worstShear(plies: readonly InterlaminarPly[]): InterlaminarPly | null {
  return plies.reduce<InterlaminarPly | null>(
    (least, ply) => (ply.reserve_factor !== null && ply.reserve_factor < (least?.reserve_factor ?? Infinity) * (1 - 1e-9) ? ply : least),
    null,
  );
}

export function strengthVerdict(result: StrengthResult, materials: Record<string, MaterialDto>): StrengthVerdict {
  const { layer_results: layers, layer_contributions: plies, interlaminar, interlaminar_error: noShear } = result;
  if (layers.length === 0) return { state: "noPlies" };

  const incomplete = new Set<string>();
  const complete = layers.filter((layer, i) => {
    const id = plies[i]?.material_id ?? "";
    const material = materials[id];
    if (material && criteriaOfPly(layer).every((c) => hasStrengthsFor(material, c))) return true;
    incomplete.add(id);
    return false;
  });

  // Judged on the plies with strengths alone: a strength of zero gives a
  // reserve of zero, which is a gap in the data and not a failure.
  const critical = complete[criticalLayerIndex(complete)];
  const governing = critical && governingSurface(critical);
  const inPlies = governing?.rf.minimal_reserve_factor ?? Infinity;
  const between = worstShear(interlaminar?.plies ?? []);
  const smallest =
    between && between.reserve_factor! < inPlies
      ? { reserve: between.reserve_factor!, layerNumber: between.layer_number, place: "shear" as const, mode: "", criterion: "" }
      : governing && {
          reserve: inPlies,
          layerNumber: critical.layer_number,
          place: governing.position,
          mode: governing.rf.failure_name,
          criterion: governing.criterion,
          ...(governing.level !== undefined ? { level: governing.level } : {}),
        };

  if (smallest && smallest.reserve < 1) return { state: "fails", ...smallest };
  if (incomplete.size > 0) return { state: "missingStrengths", materialIds: [...incomplete] };
  const unknown = layers.filter(hasNoNumber);
  if (unknown.length > 0) return { state: "notANumber", layerNumbers: unknown.map((l) => l.layer_number) };
  if (noShear) return { state: "noShear" };
  const lacking = (interlaminar?.plies ?? []).flatMap((ply, i) => (ply.strength_missing ? [plies[i]?.material_id ?? ""] : []));
  if (lacking.length > 0) return { state: "missingStrengths", materialIds: [...new Set(lacking)], shear: true };
  if (!smallest || smallest.reserve === Infinity) return { state: "unloaded" };
  return { state: "holds", ...smallest };
}

/** The smallest reserve factor where one may be given, or null. */
export function reserveOf(verdict: StrengthVerdict | null | undefined): number | null {
  return verdict?.state === "holds" || verdict?.state === "fails" ? verdict.reserve : null;
}

/** How many plies fail, in themselves or by the shear beside them. */
export function failedPlies({ layer_results: layers, interlaminar }: Pick<StrengthResult, "layer_results" | "interlaminar">): number {
  return layers.filter((layer, i) => layer.failed || (interlaminar?.plies[i]?.reserve_factor ?? Infinity) < 1).length;
}
