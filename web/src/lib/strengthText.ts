import type { LoadCase } from "../store/laminateAtoms";
import { failureModeLabel, type Locale, type useT } from "../i18n";
import { formatEntered } from "./numberFormat";
import { plyName } from "./plyName";
import type { StrengthVerdict } from "./strengthVerdict";
import { checkName } from "./types";

/** What governs the strength, in words: the ply, how it fails and, where it is
 *  not 1, the load level the reserve factor contains - or the shear beside it. */
export function governingText(
  result: Extract<StrengthVerdict, { state: "holds" | "fails" }>,
  config: Parameters<typeof plyName>[1],
  t: ReturnType<typeof useT>,
  locale: Locale,
): string {
  const ply = plyName(result.layerNumber, config, t);
  if (result.place === "shear") return t("strength.shear.governing", { ply });
  return [
    t(result.place === "middle" ? "strength.governingMiddle" : "verdict.governing", {
      ply,
      mode: failureModeLabel(locale, result.mode) || "–",
    }),
    result.level === undefined || result.level === 1 ? null : checkName(result.criterion, result.level, t, locale),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** The transverse forces of a load case: "Qx = 100 N/mm". */
export function forcesText({ q_x, q_y }: NonNullable<LoadCase["transverse"]>, locale: Locale): string {
  return [["Qx", q_x] as const, ["Qy", q_y] as const]
    .filter(([, q]) => q !== 0)
    .map(([name, q]) => `${name} = ${formatEntered(q, locale)} N/mm`)
    .join(", ");
}

/** Said wherever a calculation leaves the transverse forces of a load case
 *  out: its result would otherwise pass for the whole answer. */
export function shearIgnored({ name, transverse }: LoadCase, t: ReturnType<typeof useT>, locale: Locale): string {
  return t("strength.shear.ignored", { name, forces: forcesText(transverse ?? { q_x: 0, q_y: 0 }, locale) });
}
