// The result tables as data: one function per table, used by the table's
// copy and CSV actions on screen and by the report.
//
// Pure, and in canonical units like everything a `TableModel` holds - the
// serializer converts into the user's units. What they take is what the
// screen shows the table from; what they add is only the words, through a
// `translate` bound to the language the table is for.

import type { Cell, Column, TableModel } from "../export/table";
import type { MessageKey, MessageParams, Locale } from "../../i18n";
import { failureModeLabel } from "../../i18n";
import {
  checkName,
  criterionName,
  type EngineeringConstantsDto,
  type FailureType,
  type LayerResultDto,
  type MaterialDto,
} from "../types";
import { criticalLayerIndex, governingSurface, METRIC_LABEL_KEYS, PLACE_KEYS, toMetric, type FailureMetric } from "../failureMetric";
import { blockScale, formatEntered, withoutNoise } from "../numberFormat";
import type { LaminateConfig, LoadCase } from "../../store/laminateAtoms";
import { DOF_NAMES } from "../constants";
import { checksOf } from "../criteriaList";
import { symText } from "../symbols";

export type Translate = (key: MessageKey, params?: MessageParams) => string;

/** A value the arithmetic left behind where there is exactly zero - a
 *  symmetric laminate's B block - as the zero the screen shows. */
function denoise(matrix: number[][]): number[][] {
  return matrix.map((row, i) => row.map((v, j) => withoutNoise(v, blockScale(matrix, i, j))));
}

const AXIS = ["1", "2", "6", "1", "2", "6"];

function matrixTable(title: string, matrix: number[][]): TableModel {
  return {
    title,
    columns: [{ key: "row", label: "" }, ...AXIS.map((label, j) => ({ key: `c${j}`, label }))],
    rows: matrix.map((row, i) => [AXIS[i], ...row]),
  };
}

export function abdTable(abd: number[][], t: Translate): TableModel {
  return matrixTable(t("abd.title"), denoise(abd));
}

/** Both as the core returned them, for the raw data. */
export function rawMatrixTables(abd: number[][], abdInv: number[][], t: Translate): TableModel[] {
  return [matrixTable(t("abd.title"), abd), matrixTable(t("info.abdInv"), abdInv)];
}

export function abdInverseTable(abdInv: number[][], t: Translate): TableModel {
  return matrixTable(t("info.abdInv"), denoise(abdInv));
}

/**
 * The engineering constants, one row per variant and one column per
 * constant - the screen's table turned on its side, because a column holds
 * one quantity here and a unit belongs to a column.
 */
export function engineeringConstantsTable(ec: EngineeringConstantsDto, t: Translate): TableModel {
  const variants: [string, "simple" | "fixed" | "bend_simple" | "bend_fixed"][] = [
    [`${t("info.membrane")}, ${t("info.withoutPoisson")}`, "simple"],
    [`${t("info.membrane")}, ${t("info.withPoisson")}`, "fixed"],
    [`${t("info.bending")}, ${t("info.withoutPoisson")}`, "bend_simple"],
    [`${t("info.bending")}, ${t("info.withPoisson")}`, "bend_fixed"],
  ];
  const columns: Column[] = [
    { key: "variant", label: "" },
    { key: "ex", label: "Ex", category: "stiffness" },
    { key: "ey", label: "Ey", category: "stiffness" },
    { key: "g", label: "Gxy", category: "stiffness" },
    { key: "nuxy", label: "νxy", category: "poissonRatio" },
    { key: "nuyx", label: "νyx", category: "poissonRatio" },
  ];
  // The restrained Poisson ratios are left empty, as on screen and in eLamX
  // (see LaminateInfoPanel).
  const poisson = (variant: string, name: "nuxy" | "nuyx"): Cell =>
    variant.endsWith("fixed") ? null : ec[`${name}_${variant}` as keyof EngineeringConstantsDto];
  return {
    title: t("info.constants"),
    columns,
    rows: variants.map(([label, v]) => [
      label,
      ec[`ex_${v}` as keyof EngineeringConstantsDto],
      ec[`ey_${v}` as keyof EngineeringConstantsDto],
      ec[`g_${v}` as keyof EngineeringConstantsDto],
      poisson(v, "nuxy"),
      poisson(v, "nuyx"),
    ]),
  };
}

export function expansionTable(alpha: number[], beta: number[], t: Translate): TableModel {
  return {
    title: t("info.expansion"),
    columns: [
      { key: "dir", label: "" },
      { key: "alpha", label: "αT", category: "thermalExpansion" },
      { key: "beta", label: "β", category: "hygralExpansion" },
    ],
    rows: ["x", "y", "xy"].map((d, i) => [d, alpha[i], beta[i]]),
  };
}

/** A reserve as a cell - in words where it is not known, as on screen: an
 *  empty cell would leave open whether the ply was checked at all. */
export function reserveCell(value: number, t: Translate): Cell {
  return Number.isNaN(value) ? t("strength.undetermined") : value;
}

/** The ply results as the ply table shows them, in the chosen metric. */
export function layerResultsTable(
  layers: readonly LayerResultDto[],
  options: { metric: FailureMetric; minOnly: boolean; t: Translate; locale: Locale },
): TableModel {
  const { metric, minOnly, t, locale } = options;
  const metricName = t(METRIC_LABEL_KEYS[metric]);
  const smallest = criticalLayerIndex(layers);
  // Without a load every ply holds alike, and none of them governs.
  const critical = smallest >= 0 && governingSurface(layers[smallest]).rf.minimal_reserve_factor !== Infinity ? smallest : -1;
  const middles = layers.some((l) => l.middle);
  const mode = (name: string) => failureModeLabel(locale, name) || null;
  const status = (l: LayerResultDto) => {
    const rf = governingSurface(l).rf.minimal_reserve_factor;
    return Number.isNaN(rf) ? t("strength.undetermined") : t(l.failed ? "layerResults.failed" : "layerResults.passed");
  };
  const nr = (l: LayerResultDto, i: number) => (i === critical ? `⌖ ${l.layer_number}` : String(l.layer_number));
  if (minOnly) {
    return {
      title: t("layerResults.title"),
      columns: [
        { key: "nr", label: t("layers.column.nr") },
        { key: "metric", label: metricName, category: "reserveFactor" },
        { key: "surface", label: t("layerResults.surface") },
        { key: "mode", label: t("layerResults.mode") },
        { key: "criterion", label: t("layerResults.criterion") },
        { key: "status", label: t("layerResults.status") },
      ],
      rows: layers.map((l, i) => {
        const g = governingSurface(l);
        return [
          nr(l, i),
          reserveCell(toMetric(g.rf.minimal_reserve_factor, metric), t),
          t(PLACE_KEYS[g.position]),
          mode(g.rf.failure_name),
          checkName(g.criterion, g.level, t, locale),
          status(l),
        ];
      }),
    };
  }
  return {
    title: t("layerResults.title"),
    columns: [
      { key: "nr", label: t("layers.column.nr") },
      { key: "rf-lower", label: t("layerResults.metricLower", { metric: metricName }), category: "reserveFactor" },
      { key: "mode-lower", label: t("layerResults.modeLower") },
      ...(middles
        ? [
            { key: "rf-middle", label: t("strength.metricMiddle", { metric: metricName }), category: "reserveFactor" as const },
            { key: "mode-middle", label: t("strength.modeMiddle") },
          ]
        : []),
      { key: "rf-upper", label: t("layerResults.metricUpper", { metric: metricName }), category: "reserveFactor" },
      { key: "mode-upper", label: t("layerResults.modeUpper") },
      { key: "criterion", label: t("layerResults.criterion") },
      { key: "status", label: t("layerResults.status") },
    ],
    rows: layers.map((l, i) => [
      nr(l, i),
      reserveCell(toMetric(l.rr_lower.minimal_reserve_factor, metric), t),
      mode(l.rr_lower.failure_name),
      ...(middles
        ? [reserveCell(toMetric(l.middle?.rr.minimal_reserve_factor ?? NaN, metric), t), mode(l.middle?.rr.failure_name ?? "")]
        : []),
      reserveCell(toMetric(l.rr_upper.minimal_reserve_factor, metric), t),
      mode(l.rr_upper.failure_name),
      checkName(governingSurface(l).criterion, governingSurface(l).level, t, locale),
      status(l),
    ]),
  };
}

/** Whether a laminate's plies have more than one criterion, so that the
 *  criterion matrix says something the ply table does not. */
export function hasCriterionMatrix(layers: readonly LayerResultDto[]): boolean {
  return layers.some((l) => l.by_criterion.length > 0);
}

/** A column of the criterion matrix. The same criterion at another load level
 *  is another one: its reserve factor contains the level. */
export interface MatrixCheck {
  key: string;
  id: string;
  level: number;
}

const matrixCheck = (id: string, level = 1): MatrixCheck => ({ key: `${id}|${level}`, id, level });

/** What governs a ply as a whole. */
export function governingCheck(layer: LayerResultDto): MatrixCheck {
  const { criterion, level } = governingSurface(layer);
  return matrixCheck(criterion, level);
}

/** The columns in the order the criteria first appear, primary ones first. */
export function matrixChecks(layers: readonly LayerResultDto[]): MatrixCheck[] {
  const checks = new Map<string, MatrixCheck>();
  for (const layer of layers) {
    const own = layer.by_criterion.length > 0 ? layer.by_criterion.map((b) => matrixCheck(b.id, b.level)) : [governingCheck(layer)];
    for (const check of own) if (!checks.has(check.key)) checks.set(check.key, check);
  }
  return [...checks.values()];
}

/** A ply's value for one of them, its smaller surface - or its middle, where
 *  that governs the ply; null where it is not checked so. A ply with one criterion has no list, its own value is that
 *  criterion's. */
export function matrixReserve(layer: LayerResultDto, key: string): number | null {
  const entry =
    layer.by_criterion.length > 0
      ? layer.by_criterion.find((b) => matrixCheck(b.id, b.level).key === key)
      : governingCheck(layer).key === key
        ? layer
        : undefined;
  if (!entry) return null;
  const governing = governingSurface(layer);
  if (governing.position === "middle" && governingCheck(layer).key === key) return governing.rf.minimal_reserve_factor;
  return Math.min(entry.rr_lower.minimal_reserve_factor, entry.rr_upper.minimal_reserve_factor);
}

/** Every criterion's own value per ply (F2.3); an empty cell where a ply is
 *  not checked against that criterion. See CriterionMatrix. */
export function criterionMatrixTable(
  layers: readonly LayerResultDto[],
  options: { metric: FailureMetric; t: Translate; locale: Locale },
): TableModel {
  const { metric, t, locale } = options;
  const checks = matrixChecks(layers);
  return {
    title: t("criterionMatrix.title"),
    columns: [
      { key: "nr", label: t("layers.column.nr") },
      ...checks.map((c) => ({ key: c.key, label: checkName(c.id, c.level, t, locale), category: "reserveFactor" as const })),
      { key: "governing", label: t("layerResults.criterion") },
    ],
    rows: layers.map((layer) => {
      const values = checks.map(({ key }) => {
        const value = matrixReserve(layer, key);
        return value === null ? null : reserveCell(toMetric(value, metric), t);
      });
      const known = !Number.isNaN(governingSurface(layer).rf.minimal_reserve_factor);
      return [String(layer.layer_number), ...values, known ? checkName(governingSurface(layer).criterion, governingSurface(layer).level, t, locale) : null];
    }),
  };
}

const FAILURE_TYPE_KEYS: Record<FailureType, MessageKey> = {
  FiberFailure: "lpf.type.ff",
  MatrixFailure: "lpf.type.iff",
  GeneralMaterialFailure: "lpf.type.gmf",
  Undamaged: "lpf.type.none",
};

/** One step of the last-ply-failure path, as the module lists it. */
export interface LpfPathRow {
  index: number;
  layerNumber: number;
  reserveFactor: number;
  failureName: string;
  failureType: FailureType;
  criterionId: string;
  matrixFailedCount: number;
  fibreFailedCount: number;
  plyCount: number;
}

export function lpfPathTable(path: readonly LpfPathRow[], t: Translate, locale: Locale): TableModel {
  return {
    title: t("lpf.path.title"),
    columns: [
      { key: "step", label: t("lpf.path.column.step"), decimals: 0 },
      { key: "layer", label: t("lpf.path.column.layer"), decimals: 0 },
      { key: "type", label: t("lpf.path.column.type") },
      { key: "criterion", label: t("lpf.path.column.criterion") },
      { key: "mode", label: t("lpf.path.column.mode") },
      { key: "rf", label: t("lpf.path.column.rf"), category: "reserveFactor" },
      { key: "damage", label: t("lpf.path.column.damage") },
    ],
    rows: path.map((r) => [
      r.index,
      r.layerNumber,
      t(FAILURE_TYPE_KEYS[r.failureType]),
      criterionName(r.criterionId, t),
      failureModeLabel(locale, r.failureName) || null,
      r.reserveFactor,
      t("lpf.path.damage", { iff: r.matrixFailedCount, ff: r.fibreFailedCount, total: r.plyCount }),
    ]),
  };
}

export function bucklingModesTable(eigenvalues: readonly number[], t: Translate): TableModel {
  return {
    title: t("buckling.modes.list"),
    columns: [
      { key: "nr", label: t("buckling.modes.column.nr"), decimals: 0 },
      { key: "factor", label: t("buckling.loadFactor") },
      { key: "ratio", label: t("buckling.modes.column.ratio"), decimals: 2 },
    ],
    rows: eigenvalues.map((value, i) => [i + 1, value, value / eigenvalues[0]]),
  };
}

export function vibrationModesTable(frequencies: readonly number[], t: Translate): TableModel {
  return {
    title: t("vibration.modes.title"),
    columns: [
      { key: "nr", label: t("vibration.modes.nr"), decimals: 0 },
      { key: "frequency", label: `${t("vibration.modes.frequency")}` },
      { key: "ratio", label: t("vibration.modes.ratio") },
    ],
    rows: frequencies.map((f, i) => [i + 1, f, f / frequencies[0]]),
  };
}

/** The materials a set of laminates uses, their elastic constants and
 *  strengths. */
export function materialsTable(materials: readonly MaterialDto[], t: Translate): TableModel {
  return {
    title: t("report.section.materials"),
    columns: [
      { key: "name", label: t("report.material.name") },
      { key: "e_par", label: "E∥", category: "stiffness", entered: true },
      { key: "e_nor", label: "E⊥", category: "stiffness", entered: true },
      { key: "nue12", label: "ν∥⊥", category: "poissonRatio", entered: true },
      { key: "g", label: "G∥⊥", category: "stiffness", entered: true },
      { key: "rho", label: "ρ", category: "density", entered: true },
      { key: "r_par_ten", label: `R∥,${t("material.sym.tension")}`, category: "stress", entered: true },
      { key: "r_par_com", label: `R∥,${t("material.sym.compression")}`, category: "stress", entered: true },
      { key: "r_nor_ten", label: `R⊥,${t("material.sym.tension")}`, category: "stress", entered: true },
      { key: "r_nor_com", label: `R⊥,${t("material.sym.compression")}`, category: "stress", entered: true },
      { key: "r_shear", label: "R⊥∥", category: "stress", entered: true },
    ],
    rows: materials.map((m) => [
      m.name,
      m.e_par,
      m.e_nor,
      m.nue12,
      m.g,
      m.rho,
      m.r_par_ten,
      m.r_par_com,
      m.r_nor_ten,
      m.r_nor_com,
      m.r_shear,
    ]),
  };
}

/** The plies as they are defined - the half that is edited, for a symmetric
 *  laminate; the report says so beside it. */
export function layupTable(
  config: LaminateConfig,
  materials: readonly MaterialDto[],
  t: Translate, locale: Locale): TableModel {
  const materialName = (id: string) => materials.find((m) => m.id === id)?.name ?? id;
  return {
    title: t("report.layup.title"),
    columns: [
      { key: "nr", label: t("layers.column.nr"), decimals: 0 },
      { key: "name", label: t("report.layup.name") },
      { key: "material", label: t("report.layup.material") },
      { key: "angle", label: t("report.layup.angle"), category: "angle", entered: true },
      { key: "thickness", label: t("report.layup.thickness"), category: "thickness", entered: true },
      { key: "criteria", label: t("layerResults.criterion") },
    ],
    rows: config.layers.map((l, i) => [
      i + 1,
      l.name,
      materialName(l.materialId),
      l.angle,
      l.thickness,
      checksOf(l).map((c) => checkName(c.id, c.level, t, locale)).join(", "),
    ]),
  };
}

/** One row per load case, each degree of freedom as the load or the strain
 *  it prescribes. */
export function loadCasesTable(cases: readonly LoadCase[], t: Translate, locale: Locale): TableModel {
  const forces = cases.some((c) => c.transverse);
  return {
    title: t("report.section.loadCases"),
    columns: [
      { key: "name", label: t("report.loadCase.name") },
      ...DOF_NAMES.map((d, i) => ({ key: `dof${i}`, label: `${symText(d.load)} | ${symText(d.strain)}`, entered: true as const })),
      ...(forces ? ["Qx", "Qy"].map((label) => ({ key: label, label, entered: true as const })) : []),
      { key: "dt", label: "ΔT", category: "temperatureDelta" as const, entered: true },
      { key: "dh", label: "Δc", category: "percent" as const, entered: true },
    ],
    rows: cases.map((c) => [
      c.keepHygrothermalConstant ? `${c.name} (${t("strength.keep")})` : c.name,
      ...c.dofValues.map((v, i) => (c.useStrain[i] ? `${symText(DOF_NAMES[i].strain)} = ${formatEntered(v, locale)}` : v)),
      ...(forces ? [c.transverse?.q_x ?? 0, c.transverse?.q_y ?? 0] : []),
      c.deltaT,
      c.deltaH,
    ]),
  };
}
