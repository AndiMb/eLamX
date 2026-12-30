// What may be said about the strength of a laminate, from one result.
//
// "Holds" is the one word here somebody might build on, so it is said last:
// only when every ply has strengths for every criterion it is checked with,
// and every criterion came to a number. A single certain failure is enough
// for the opposite.
import { criticalLayerIndex, governingSurface } from "./failureMetric";
import type { LayerContributionDto, LayerResultDto, MaterialDto, ReserveFactorDto } from "./types";

export type StrengthVerdict =
  | { state: "noPlies" }
  /** No criterion sees any stress: every reserve is infinite. */
  | { state: "unloaded" }
  /** Strengths that are zero, not a number or not there. */
  | { state: "missingStrengths"; materialIds: string[] }
  /** Strengths are there, and a criterion still has no number. */
  | { state: "notANumber"; layerNumbers: number[] }
  | { state: "holds" | "fails"; layerNumber: number; rf: ReserveFactorDto; criterion: string; level?: number; middle?: true };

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

const worst = ({ position, rf, criterion, level }: ReturnType<typeof governingSurface>) => ({
  rf,
  criterion,
  ...(level !== undefined ? { level } : {}),
  ...(position === "middle" ? { middle: true as const } : {}),
});

export function strengthVerdict(
  layers: readonly LayerResultDto[],
  plies: readonly Pick<LayerContributionDto, "material_id">[],
  materials: Record<string, MaterialDto>,
): StrengthVerdict {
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
  const rf = governing?.rf;
  if (rf && rf.minimal_reserve_factor < 1) return { state: "fails", layerNumber: critical.layer_number, ...worst(governing) };
  if (incomplete.size > 0) return { state: "missingStrengths", materialIds: [...incomplete] };
  const unknown = layers.filter(hasNoNumber);
  if (unknown.length > 0) return { state: "notANumber", layerNumbers: unknown.map((l) => l.layer_number) };
  if (!rf || rf.minimal_reserve_factor === Infinity) return { state: "unloaded" };
  return { state: "holds", layerNumber: critical.layer_number, ...worst(governing) };
}
