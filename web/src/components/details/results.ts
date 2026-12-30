// What the pages of the details read out of their results, for the page and for
// its line in the head alike.
import { plain } from "../../lib/details/messages";
import type { TableModel } from "../../lib/export/table";
import type { BoltCheckResult } from "../../lib/generated/BoltCheckResult";
import type { BoltedJointResult } from "../../lib/generated/BoltedJointResult";
import type { BondedJointResult } from "../../lib/generated/BondedJointResult";
import type { CornerResult } from "../../lib/generated/CornerResult";
import type { CouponResult } from "../../lib/generated/CouponResult";
import type { NotchResult } from "../../lib/generated/NotchResult";
import { formatSignificant } from "../../lib/numberFormat";
import type { PressureVesselInput } from "../../lib/generated/PressureVesselInput";
import type { ProfileInput } from "../../lib/generated/ProfileInput";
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

/** Null without a load. The core's own note says so then. */
export function notchAnswer(result: NotchResult): ProofAnswer | null {
  if (result.notes.some((note) => note.code === "no_load")) return null;
  return { reserve: result.reserve_factor, complete: true, detail: "" };
}

/** Null where nothing pulls the plies apart. */
export function cornerAnswer(result: CornerResult, t: DetailT, locale: string): ProofAnswer | null {
  if (result.notes.some((note) => note.code === "corner_closing" || note.code === "corner_unloaded")) return null;
  const at = result.radius !== null && result.layer_number !== null;
  return {
    reserve: result.reserve_factor,
    complete: true,
    detail: words(
      at ? t("corner.where", { radius: formatSignificant(result.radius!, 4, locale), nr: result.layer_number! }) : null,
      lacking(result.reserve_factor !== null, t),
    ),
  };
}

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

/** One line per check, as copied and as shown. */
export function checkTable(result: BoltedJointResult, t: DetailT) {
  return {
    title: t("joints.out.title"),
    columns: [
      { key: "check", label: t("joints.out.check") },
      { key: "stress", label: t("joints.out.stress"), category: "stress" as const },
      { key: "rf", label: t("joints.out.reserve"), category: "reserveFactor" as const },
      { key: "bolt", label: t("joints.out.bolt"), decimals: 0 },
    ],
    rows: result.checks.map((check) => {
      const at = worstBolt(check);
      return [t(`bolted.check.${check.check}`), check.stresses[at], check.reserve_factors?.[at] ?? null, at + 1];
    }),
  };
}

export function wallTable(result: ProfileResult, t: DetailT) {
  return {
    title: t("profile.out.title"),
    columns: [
      { key: "wall", label: t("profile.out.wall") },
      { key: "ncrit", label: `${t("profile.out.local")} [N/mm]`, notation: true as const },
      { key: "rfb", label: t("profile.out.reserve.local"), category: "reserveFactor" as const },
      { key: "rfs", label: t("profile.out.reserve.strength"), category: "reserveFactor" as const },
    ],
    rows: result.walls.map((w) => [t(`profile.part.${w.part}`), w.buckling_load, w.buckling_reserve, w.strength_reserve]),
  };
}

export const wave = (share: TubeResult["shares"][number]) => `${share.axial_waves} × ${share.circumferential_waves}`;

export function sharesTable(result: TubeResult, t: DetailT) {
  return {
    title: t("tube.buckling"),
    columns: [
      { key: "load", label: t("tube.share") },
      { key: "present", label: t("tube.present") },
      { key: "classic", label: t("tube.classic") },
      { key: "gamma", label: t("tube.gamma") },
      { key: "allowable", label: t("tube.allowable") },
      { key: "ratio", label: t("tube.ratio"), limit: 1 },
      { key: "waves", label: t("tube.waves") },
    ],
    rows: result.shares.map((s) => [t(`tube.share.${s.kind}`), s.present, s.classic, s.knock_down, s.allowable, s.ratio, wave(s)]),
  };
}

/** The three strengths a series gives, with the factor k they come from. */
export function strengths(result: CouponResult) {
  return [
    { basis: "mean", k: null, value: result.mean },
    { basis: "b", k: result.k_b, value: result.b_basis },
    { basis: "a", k: result.k_a, value: result.a_basis },
  ] as const;
}

export function strengthTable(result: CouponResult, unit: string, t: DetailT) {
  return {
    title: t("tests.out.title"),
    columns: [
      { key: "basis", label: t("tests.out.basis") },
      { key: "k", label: "k" },
      { key: "strength", label: `${t("tests.out.strength")} [${unit}]` },
    ],
    rows: strengths(result).map((s) => [t(`tests.out.basis.${s.basis}`), s.k, s.value]),
  };
}

/** What a proof comes to, in its line and in the report alike. */
export interface ProofAnswer {
  /** The smallest reserve factor, null without any. */
  reserve: number | null;
  /** Whether everything that has to be checked was: "holds" says so. */
  complete: boolean;
  /** Without a load there is nothing to prove. */
  unloaded?: boolean;
  detail: string;
}

export type ProofState = "holds" | "fails" | "unknown" | "unloaded";

export function proofState({ reserve, complete, unloaded }: Omit<ProofAnswer, "detail">): ProofState {
  if (unloaded) return "unloaded";
  if (reserve !== null && reserve < 1) return "fails";
  return reserve !== null && complete ? "holds" : "unknown";
}

const words = (...parts: (string | null | undefined)[]) => parts.filter(Boolean).join(" · ");
const lacking = (complete: boolean, t: DetailT) => (complete ? null : t("line.missingStrengths"));

export function boltedAnswer(result: BoltedJointResult, t: DetailT): ProofAnswer {
  const complete = !missingStrength(result);
  return { reserve: result.critical?.reserve_factor ?? null, complete, detail: words(criticalText(result, t), lacking(complete, t)) };
}

export function bondedAnswer(result: BondedJointResult, t: DetailT): ProofAnswer {
  const { reserve, name, complete } = bondedReserve(result, t);
  return { reserve, complete, detail: words(name, lacking(complete, t)) };
}

export function profileAnswer(result: ProfileResult, input: ProfileInput, t: DetailT): ProofAnswer {
  const complete = !result.walls.some((w) => w.strength_missing);
  const unloaded = [input.force_n, input.moment_y, input.moment_z, input.torque].every((load) => load === 0);
  return { reserve: result.critical?.reserve_factor ?? null, complete, unloaded, detail: words(profileCritical(result, t), lacking(complete, t)) };
}

export function tubeAnswer(result: TubeResult, input: PressureVesselInput, t: DetailT): ProofAnswer {
  const { reserve_factor: reserve } = result;
  const known = reserve !== null && Number.isFinite(reserve);
  // Without the length the buckling is open, whatever the strength says.
  const length = result.notes.some((note) => note.code === "no_length");
  const unloaded = !input.pressure && !input.axial_force && !input.bending_moment && !input.torque;
  return {
    reserve: known ? reserve : null,
    complete: !length,
    unloaded,
    detail: words(known ? tubeCritical(result, t) : null, length ? t("note.no_length") : null),
  };
}
