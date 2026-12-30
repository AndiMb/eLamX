// What the raw data view and the ply table share: the state of every ply as a
// table, and the formulas behind a result. The numbers of the raw data
// themselves come from the core - see ./rawTables.
import { withoutLengthNoise } from "./numberFormat";
import type { Cell, Column, TableModel } from "./export/table";
import type { Formula } from "./formulas";
import {
  aMatrixFormula,
  bucklingFormula,
  exFormula,
  localQFormula,
  qBarFormula,
} from "./formulas";
import {
  reserveCell,
  type Translate,
} from "./tables";
import { PLACE_KEYS } from "./failureMetric";
import { checkName, type BucklingResponse, type CltRequest, type CltResponse, type LayerResultDto, type MaterialDto } from "./types";
import type { BucklingRequest } from "./generated/BucklingRequest";
import type { Locale } from "../i18n";
import { failureModeLabel } from "../i18n";
import type { LayerContributionDto } from "./generated/LayerContributionDto";

interface Context {
  t: Translate;
  locale: Locale;
}

/** The names a request leaves out, by id - results do not depend on them,
 *  readers do. */
type Names = Record<string, string>;

function namedMaterials(materials: CltRequest["materials"], names: Names): MaterialDto[] {
  return Object.values(materials).flatMap((m) => (m ? [{ ...m, name: names[m.id] ?? m.id }] : []));
}

// --- per ply ----------------------------------------------------------------

const LOCAL = { stress: ["σ∥", "σ⊥", "τ∥⊥"], strain: ["ε∥", "ε⊥", "γ∥⊥"] } as const;
const GLOBAL = { stress: ["σx", "σy", "τxy"], strain: ["εx", "εy", "γxy"] } as const;

/** The places of a ply with a result: its surfaces, and its middle where that
 *  was calculated. */
export function plyPlaces(r: LayerResultDto) {
  const { middle } = r;
  return [
    { side: "upper", offset: 1, local: r.sss_upper, global: r.sss_upper_global, rf: r.rr_upper, governing: r.governing_upper, level: r.level_upper },
    ...(middle ? [{ side: "middle", offset: 0, local: middle.sss, global: middle.sss_global, rf: middle.rr, governing: middle.governing, level: middle.level } as const] : []),
    { side: "lower", offset: -1, local: r.sss_lower, global: r.sss_lower_global, rf: r.rr_lower, governing: r.governing_lower, level: r.level_lower },
  ] as const;
}

/** Stresses or strains of every ply at its upper and its lower surface, with
 *  the reserve factor there - eLamX's own ply table, two rows per ply. */
export function plyStateTable(
  results: readonly LayerResultDto[],
  contributions: readonly LayerContributionDto[],
  options: Context & { quantity: "stress" | "strain"; system: "local" | "global" },
): TableModel {
  const { t, locale, quantity, system } = options;
  const labels = (system === "local" ? LOCAL : GLOBAL)[quantity];
  const columns: Column[] = [
    { key: "nr", label: t("layers.column.nr"), decimals: 0 },
    { key: "angle", label: "θ", category: "angle" },
    { key: "side", label: t("layerResults.surface") },
    { key: "z", label: "z", category: "thickness" },
    ...labels.map((label, i) => ({ key: `c${i}`, label, category: quantity })),
    { key: "rf", label: "RF", category: "reserveFactor" as const },
    { key: "mode", label: t("layerResults.mode") },
    { key: "criterion", label: t("layers.column.criterion") },
  ];
  const rows: Cell[][] = results.flatMap((r, i) => {
    const ply = contributions[i];
    return plyPlaces(r).map(({ side, offset, local, global, rf, governing, level }) => {
      const state = system === "local" ? local : global;
      const half = (offset * ply.thickness) / 2;
      return [
        r.layer_number,
        ply.angle_deg,
        t(PLACE_KEYS[side]),
        withoutLengthNoise(ply.zm + half),
        ...state[quantity],
        reserveCell(rf.minimal_reserve_factor, t),
        failureModeLabel(locale, rf.failure_name) || null,
        checkName(governing, level, t, locale),
      ];
    });
  });
  return { title: t(`raw.ply.${quantity}.${system}`), columns, rows };
}

// --- formulas ----------------------------------------------------------------

/** The formulas behind a laminate calculation, with its numbers in them. */
export function cltFormulas(request: CltRequest, response: CltResponse, names: Names, context: Context): Formula[] {
  const materials = namedMaterials(request.materials, names);
  const contributions = response.layer_contributions;
  const first = contributions.length > 0 ? materials.find((m) => m.id === contributions[0].material_id) : undefined;
  return [
    ...(first ? [localQFormula(first, context), qBarFormula(contributions[0], first, context)] : []),
    ...(contributions.length > 0 ? [aMatrixFormula(contributions, response.abd, context, 6)] : []),
    exFormula(response.abd_inv, response.tges, response.engineering_constants, context),
  ];
}

export function bucklingFormulas({ input }: BucklingRequest, { critical_factor }: BucklingResponse, context: Context): Formula[] {
  return critical_factor == null ? [] : [bucklingFormula(critical_factor, { m: input.m, n: input.n }, context)];
}
