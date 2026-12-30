// Everything behind a result, as tables and as the core's own JSON.
//
// A calculation can only be trusted if it can be checked, so every
// calculation page opens the same view: what went in, what came of it on the
// way, what came out, and by which formula. The tables are built from the
// request and the response of the call that produced the numbers on screen
// (see `lastCall` in lib/wasm.ts); nothing is recomputed here.
import { toDelimited, type Cell, type Column, type SerializeOptions, type TableModel } from "./export/table";
import type { Formula } from "./formulas";
import {
  aMatrixFormula,
  bucklingFormula,
  exFormula,
  localQFormula,
  qBarFormula,
} from "./formulas";
import {
  rawMatrixTables,
  bucklingModesTable,
  engineeringConstantsTable,
  materialsTable,
  reserveCell,
  type Translate,
} from "./tables";
import { criterionName, type BucklingResponse, type CltRequest, type CltResponse, type LayerResultDto, type MaterialDto } from "./types";
import type { BucklingRequest } from "./generated/BucklingRequest";
import { DOF_NAMES, HYGROTHERMAL_FIELDS, LOAD_FIELDS, STRAIN_FIELDS } from "./constants";
import { symText } from "./symbols";
import { withKnownReserves } from "./knownReserves";
import type { Locale } from "../i18n";
import { failureModeLabel } from "../i18n";
import type { LayerContributionDto } from "./generated/LayerContributionDto";

export interface RawSection {
  id: "input" | "intermediate" | "result";
  tables: TableModel[];
}

export interface RawData {
  sections: RawSection[];
  formulas: Formula[];
}

interface Context {
  t: Translate;
  locale: Locale;
}

// --- shared inputs ----------------------------------------------------------

/** The names a request leaves out - results do not depend on them, readers
 *  do. */
export interface Names {
  materials: Record<string, string>;
  layers: Record<string, string>;
}

function namedMaterials(materials: CltRequest["materials"], names: Names): MaterialDto[] {
  return Object.values(materials).flatMap((m) => (m ? [{ ...m, name: names.materials[m.id] ?? m.id }] : []));
}

function requestLayupTable(laminate: CltRequest["laminate"], names: Names, t: Translate): TableModel {
  const flags = [
    laminate.symmetric ? t("layers.symmetric") : null,
    laminate.with_middle_layer ? t("layers.withMiddleLayer") : null,
    laminate.invert_z ? t("layers.invertZ") : null,
    `${t("layers.offset")} ${laminate.offset} mm`,
  ].filter(Boolean);
  return {
    title: `${t("layers.title")} (${flags.join(", ")})`,
    columns: [
      { key: "nr", label: t("layers.column.nr"), decimals: 0 },
      { key: "name", label: t("common.name") },
      { key: "angle", label: "θ", category: "angle" },
      { key: "t", label: "t", category: "thickness" },
      { key: "material", label: t("layers.column.material") },
      { key: "criterion", label: t("layers.column.criterion") },
    ],
    rows: laminate.layers.map((l, i) => [
      i + 1,
      names.layers[l.id] ?? "",
      l.angle,
      l.thickness,
      names.materials[l.material_id] ?? l.material_id,
      [l.criterion_id, ...(l.extra_criteria ?? [])].map((c) => (c ? criterionName(c, t) : "")).join(", "),
    ]),
  };
}

// --- per ply ----------------------------------------------------------------

const LOCAL = { stress: ["σ∥", "σ⊥", "τ∥⊥"], strain: ["ε∥", "ε⊥", "γ∥⊥"] } as const;
const GLOBAL = { stress: ["σx", "σy", "τxy"], strain: ["εx", "εy", "γxy"] } as const;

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
    return (["upper", "lower"] as const).map((side) => {
      const state = side === "upper" ? (system === "local" ? r.sss_upper : r.sss_upper_global) : system === "local" ? r.sss_lower : r.sss_lower_global;
      const rf = side === "upper" ? r.rr_upper : r.rr_lower;
      const half = ((side === "upper" ? 1 : -1) * ply.thickness) / 2;
      return [
        r.layer_number,
        ply.angle_deg,
        t(side === "upper" ? "common.top" : "common.bottom"),
        ply.zm + half,
        ...state[quantity],
        reserveCell(rf.minimal_reserve_factor, t),
        failureModeLabel(locale, rf.failure_name) || null,
        criterionName(side === "upper" ? r.governing_upper : r.governing_lower, t),
      ];
    });
  });
  return { title: t(`raw.ply.${quantity}.${system}`), columns, rows };
}

/** The transformed stiffness and the position of every ply - the step
 *  between a material's constants and the ABD matrix. */
function plyStiffnessTable(contributions: readonly LayerContributionDto[], t: Translate): TableModel {
  const entries: [string, number, number][] = [
    ["Q̄11", 0, 0],
    ["Q̄12", 0, 1],
    ["Q̄22", 1, 1],
    ["Q̄16", 0, 2],
    ["Q̄26", 1, 2],
    ["Q̄66", 2, 2],
  ];
  return {
    title: t("raw.plyStiffness"),
    columns: [
      { key: "nr", label: t("layers.column.nr"), decimals: 0 },
      { key: "angle", label: "θ", category: "angle" },
      { key: "t", label: "t", category: "thickness" },
      { key: "zm", label: "zm", category: "thickness" },
      ...entries.map(([label]) => ({ key: label, label, category: "stiffness" as const })),
    ],
    rows: contributions.map((c) => [
      c.layer_number,
      c.angle_deg,
      c.thickness,
      c.zm,
      ...entries.map(([, i, j]) => c.q_global[i][j]),
    ]),
  };
}

// --- the two curated calculations -------------------------------------------

export function cltRawData(request: CltRequest, solved: CltResponse, names: Names, context: Context): RawData {
  const { t } = context;
  const { clt: response } = withKnownReserves(solved, request.materials as Record<string, MaterialDto>);
  const materials = namedMaterials(request.materials, names);
  const contributions = response.layer_contributions;
  const firstMaterial = contributions.length > 0 ? materials.find((m) => m.id === contributions[0].material_id) : undefined;
  const loads: TableModel = {
    title: t("raw.prescribed"),
    columns: [
      { key: "size", label: t("raw.quantity") },
      { key: "value", label: t("raw.value") },
      { key: "unit", label: t("raw.unit") },
    ],
    rows: [
      ...DOF_NAMES.map((d, i) =>
        request.use_strain[i]
          ? [symText(d.strain), request.strains[STRAIN_FIELDS[i]], i < 3 ? "–" : "1/mm"]
          : [symText(d.load), request.loads[LOAD_FIELDS[i]], i < 3 ? "N/mm" : "N"],
      ),
      ["ΔT", request.loads.delta_t, "K"],
      ["Δc", request.loads.delta_h, "%"],
    ],
  };
  const equilibrium: TableModel = {
    title: t("raw.solved"),
    columns: [
      { key: "load", label: t("raw.quantity") },
      { key: "mech", label: t("raw.mechanical") },
      { key: "hygro", label: t("raw.hygrothermal") },
      { key: "strain", label: t("raw.strain") },
      { key: "value", label: t("raw.value") },
    ],
    rows: DOF_NAMES.map((d, i) => [
      symText(d.load),
      response.loads[LOAD_FIELDS[i]],
      response.loads[HYGROTHERMAL_FIELDS[i]] ?? null,
      symText(d.strain),
      response.strains[STRAIN_FIELDS[i]],
    ]),
  };
  const plies = (quantity: "stress" | "strain", system: "local" | "global") =>
    plyStateTable(response.layer_results, contributions, { ...context, quantity, system });
  return {
    sections: [
      {
        id: "input",
        tables: [materialsTable(materials, t), requestLayupTable(request.laminate, names, t), loads],
      },
      {
        id: "intermediate",
        tables: [plyStiffnessTable(contributions, t), ...rawMatrixTables(response.abd, response.abd_inv, t)],
      },
      {
        id: "result",
        tables: [
          equilibrium,
          plies("stress", "local"),
          plies("strain", "local"),
          plies("stress", "global"),
          plies("strain", "global"),
          engineeringConstantsTable(response.engineering_constants, t),
        ],
      },
    ],
    formulas: [
      ...(firstMaterial ? [localQFormula(firstMaterial, context), qBarFormula(contributions[0], firstMaterial, context)] : []),
      ...(contributions.length > 0 ? [aMatrixFormula(contributions, response.abd, context, 6)] : []),
      exFormula(response.abd_inv, response.tges, response.engineering_constants, context),
    ],
  };
}

export function bucklingRawData(
  request: BucklingRequest,
  response: BucklingResponse,
  names: Names,
  context: Context,
): RawData {
  const { t } = context;
  const { input } = request;
  const plate: TableModel = {
    title: t("raw.plate"),
    columns: [
      { key: "size", label: t("raw.quantity") },
      { key: "value", label: t("raw.value") },
      { key: "unit", label: t("raw.unit") },
    ],
    rows: [
      [t("plate.length"), input.length, "mm"],
      [t("plate.width"), input.width, "mm"],
      ["nx", input.n_x, "N/mm"],
      ["ny", input.n_y, "N/mm"],
      ["nxy", input.n_xy, "N/mm"],
      [t("plate.bcX"), input.bc_x, ""],
      [t("plate.bcY"), input.bc_y, ""],
      [t("plate.termsX"), input.m, ""],
      [t("plate.termsY"), input.n, ""],
      [t("plate.dMatrix"), t(`buckling.dMatrix.${D_MATRIX_KEYS[input.d_matrix]}`), ""],
    ],
  };
  const stiffeners = (input.stiffeners ?? []).map((s, i) =>
    flattenTable(`${t("plate.tab.stiffener")} ${i + 1}: ${s.name}`, s, t),
  );
  const critical: TableModel = {
    title: t("buckling.critical"),
    columns: [
      { key: "size", label: t("raw.quantity") },
      { key: "value", label: t("raw.value") },
      { key: "unit", label: t("raw.unit") },
    ],
    rows: [
      ["λ", response.critical_factor, ""],
      ...(["nx", "ny", "nxy"] as const).map((n, i) => [n, response.n_crit?.[i] ?? null, "N/mm"]),
    ],
  };
  const positive = response.modes.map((m) => m.eigenvalue).filter((v) => v >= 0 && Number.isFinite(v));
  return {
    sections: [
      {
        id: "input",
        tables: [
          materialsTable(namedMaterials(request.materials, names), t),
          requestLayupTable(request.laminate, names, t),
          plate,
          ...stiffeners,
        ],
      },
      { id: "result", tables: [critical, ...(positive.length > 0 ? [bucklingModesTable(positive, t)] : [])] },
    ],
    formulas:
      response.critical_factor == null
        ? []
        : [bucklingFormula(response.critical_factor, { m: input.m, n: input.n }, context)],
  };
}

const D_MATRIX_KEYS = {
  standard: "standard",
  special_orthotropic: "specialOrthotropic",
  d_tilde: "dTilde",
} as const;

// --- any other calculation --------------------------------------------------

/** More leaves than a reader looks through; the JSON has all of them. */
const MAX_LEAVES = 400;

/** The leaves of a JSON value by their path, `modes[0].eigenvalue`. */
export function flattenJson(value: unknown, limit = MAX_LEAVES): { rows: [string, Cell][]; omitted: number } {
  const rows: [string, Cell][] = [];
  let omitted = 0;
  const visit = (node: unknown, path: string) => {
    if (node !== null && typeof node === "object") {
      const entries = Array.isArray(node)
        ? node.map((child, i) => [`${path}[${i}]`, child] as const)
        : Object.entries(node).map(([key, child]) => [path ? `${path}.${key}` : key, child] as const);
      for (const [childPath, child] of entries) visit(child, childPath);
      return;
    }
    if (rows.length >= limit) {
      omitted += 1;
      return;
    }
    rows.push([path, typeof node === "number" || typeof node === "string" || node === null ? node : String(node)]);
  };
  visit(value, "");
  return { rows, omitted };
}

function flattenTable(title: string, value: unknown, t: Translate): TableModel {
  const { rows, omitted } = flattenJson(value);
  return {
    title,
    columns: [
      { key: "path", label: t("raw.quantity") },
      { key: "value", label: t("raw.value") },
    ],
    rows: omitted > 0 ? [...rows, [t("raw.omitted", { count: omitted }), null]] : rows,
  };
}

/** Raw data of a calculation without tables of its own: every number of the
 *  request and the response under the name the core gives it. */
export function genericRawData(request: unknown, response: unknown, t: Translate): RawData {
  return {
    sections: [
      { id: "input", tables: [flattenTable(t("raw.request"), request, t)] },
      { id: "result", tables: [flattenTable(t("raw.response"), response, t)] },
    ],
    formulas: [],
  };
}

/** Every table in one CSV: each under its title, a blank line between. */
export function combinedCsv(raw: RawData, options: SerializeOptions): string {
  return raw.sections
    .flatMap((section) => section.tables)
    .map((table) => {
      const title = toDelimited({ title: "", columns: [{ key: "title", label: table.title }], rows: [] }, options);
      return title + toDelimited(table, options);
    })
    .join("\r\n");
}

/** The file a calculation can be checked with elsewhere: the exact request
 *  and response, what made them, and the units, which the numbers alone do
 *  not say. */
export function rawJson(input: {
  calculation: string;
  version: string;
  build: string;
  request: unknown;
  response: unknown;
}): string {
  return JSON.stringify(
    {
      program: "eLamX Web",
      version: input.version,
      build: input.build,
      calculation: input.calculation,
      units: "mm, N, MPa, t/mm³, K, deg",
      request: input.request,
      response: input.response,
    },
    null,
    2,
  );
}
