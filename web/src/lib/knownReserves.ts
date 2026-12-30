// Reserve factors only where there is something to compute them from.
//
// A strength of zero gives a reserve of zero, which read as "fails" - in red,
// with a governing ply - where nothing at all is known. Here such a reserve
// becomes "not a number", which every display already treats as no value and
// no search for the governing ply picks.
import type { CltResponse, LayerContributionDto, LayerResultDto, MaterialDto, ReserveFactorDto } from "./types";
import { hasStrengthsFor } from "./strengthVerdict";

const unknown = (rf: ReserveFactorDto): ReserveFactorDto => ({ ...rf, minimal_reserve_factor: NaN, failure_name: "" });

export interface KnownReserves {
  layers: LayerResultDto[];
  /** Materials without the strengths their criteria need. */
  missing: string[];
}

/** The ply results, their reserves unknown wherever the ply's material lacks a
 *  strength one of its criteria needs - as `strengthVerdict` judges them. */
export function knownReserves(
  layers: readonly LayerResultDto[],
  plies: readonly Pick<LayerContributionDto, "material_id">[],
  materials: Record<string, MaterialDto>,
): KnownReserves {
  const missing = new Set<string>();
  const known = layers.map((layer, i): LayerResultDto => {
    const id = plies[i]?.material_id ?? "";
    const material = materials[id];
    const has = (criterion: string) => material !== undefined && hasStrengthsFor(material, criterion);
    const criteria = layer.by_criterion.length > 0 ? layer.by_criterion.map((c) => c.id) : [layer.governing_lower];
    if (criteria.every(has)) return layer;
    missing.add(id);
    return {
      ...layer,
      failed: false,
      rr_lower: unknown(layer.rr_lower),
      rr_upper: unknown(layer.rr_upper),
      ...(layer.middle ? { middle: { ...layer.middle, rr: unknown(layer.middle.rr) } } : {}),
      by_criterion: layer.by_criterion.map((c) =>
        has(c.id) ? c : { ...c, rr_lower: unknown(c.rr_lower), rr_upper: unknown(c.rr_upper) },
      ),
    };
  });
  return { layers: known, missing: [...missing] };
}

/** A whole ply calculation with its reserves treated so. */
export function withKnownReserves(
  clt: CltResponse,
  materials: Record<string, MaterialDto>,
): { clt: CltResponse; missing: string[] } {
  const { layers, missing } = knownReserves(clt.layer_results, clt.layer_contributions, materials);
  return { clt: missing.length > 0 ? { ...clt, layer_results: layers } : clt, missing };
}
