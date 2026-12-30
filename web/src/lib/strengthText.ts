import type { LaminateConfig } from "../store/laminateAtoms";
import { failureModeLabel, type Locale, type useT } from "../i18n";
import { plyName } from "./plyName";
import type { StrengthVerdict } from "./strengthVerdict";
import { checkName } from "./types";

/** What governs the strength of the plies, in words: the ply, how it fails
 *  and, where it is not 1, the load level the reserve factor contains. */
export function governingText(
  result: Extract<StrengthVerdict, { state: "holds" | "fails" }>,
  config: Parameters<typeof plyName>[1] | LaminateConfig,
  t: ReturnType<typeof useT>,
  locale: Locale,
): string {
  return [
    t(result.middle ? "strength.governingMiddle" : "verdict.governing", {
      ply: plyName(result.layerNumber, config, t),
      mode: failureModeLabel(locale, result.rf.failure_name) || "–",
    }),
    result.level === undefined || result.level === 1 ? null : checkName(result.criterion, result.level, t, locale),
  ]
    .filter(Boolean)
    .join(" · ");
}
