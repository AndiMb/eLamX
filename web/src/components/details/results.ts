// What the pages of the details read out of their results, for the page and for
// its line in the head alike.
import { plain } from "../../lib/details/messages";
import type { TableModel } from "../../lib/export/table";
import type { BoltCheckResult } from "../../lib/generated/BoltCheckResult";
import type { BoltedJointResult } from "../../lib/generated/BoltedJointResult";
import type { BondedJointResult } from "../../lib/generated/BondedJointResult";
import type { ProfileResult } from "../../lib/generated/ProfileResult";
import type { ProfileShape } from "../../lib/generated/ProfileShape";
import type { TubeResult } from "../../lib/generated/TubeResult";
import type { DetailT } from "../../i18n/details";
import type { XYSeries } from "./XYChart";

/** The bolt at which a check is worst, as an index. */
export function worstBolt(check: BoltCheckResult): number {
  const reserves = check.reserve_factors;
  if (reserves) return reserves.indexOf(Math.min(...reserves));
  const stresses = check.stresses.map(Math.abs);
  return stresses.indexOf(Math.max(...stresses));
}

/** What the checks leave open, in words for the result line. */
export const missingStrength = (result: BoltedJointResult) => result.checks.some((c) => c.reserve_factors === null);

export const criticalText = (result: BoltedJointResult, t: DetailT) =>
  result.critical ? plain(`${t(`bolted.check.${result.critical.check}`)}, ${t("joints.out.bolt")} ${result.critical.bolt}`) : undefined;

export const bondedChecks = (result: BondedJointResult, t: DetailT) => [
  { name: t("joints.out.shear"), maximum: result.max_shear, reserve: result.shear_reserve },
  ...(result.max_peel === null ? [] : [{ name: t("joints.out.peel"), maximum: result.max_peel, reserve: result.peel_reserve }]),
];

/** The smaller reserve factor, what it is about, and what is not checked. */
export function bondedReserve(result: BondedJointResult, t: DetailT) {
  const all = bondedChecks(result, t);
  const known = all.filter((c): c is typeof c & { reserve: number } => c.reserve !== null);
  const critical = known.reduce<(typeof known)[number] | null>((worst, c) => (worst === null || c.reserve < worst.reserve ? c : worst), null);
  return { reserve: critical?.reserve ?? null, name: critical?.name, complete: known.length === all.length };
}

/** Which widths a shape has besides its web. */
export const HAS_TOP: readonly ProfileShape[] = ["i", "c", "hat", "box"];
export const HAS_BOTTOM: readonly ProfileShape[] = ["i", "c", "t", "l", "hat"];

/** What decides, in words. */
export function profileCritical(result: ProfileResult, t: DetailT): string | undefined {
  const { critical } = result;
  if (!critical) return undefined;
  if (critical.check === "column") return t("profile.check.column");
  return `${t(`profile.check.${critical.check}`)}, ${t(`profile.part.${critical.part}`)}`;
}

/** Which side fails first, and where. */
export function tubeCritical(result: TubeResult, t: DetailT): string {
  const { strength_reserve_factor: strength, buckling_reserve_factor: buckling, tension, compression } = result;
  if (buckling !== null && buckling < strength) return t("tube.isBuckling");
  if (!compression) return `${t("tube.isStrength")}, ${t("tube.layer", { value: tension.layer_number })}`;
  return tension.reserve_factor <= compression.reserve_factor
    ? `${t("tube.isStrength")}, ${t("tube.layerTension", { value: tension.layer_number })}`
    : `${t("tube.isStrength")}, ${t("tube.layerCompression", { value: compression.layer_number })}`;
}

/** The curves as a table, one column each over the common axis. */
export function curveTable(title: string, x: string, series: readonly XYSeries[]): TableModel {
  return {
    title,
    columns: [{ key: "x", label: x }, ...series.map((s, i) => ({ key: `y${i}`, label: s.label }))],
    rows: (series[0]?.points ?? []).map(([at], i) => [at, ...series.map((s) => s.points[i]?.[1] ?? null)]),
  };
}
