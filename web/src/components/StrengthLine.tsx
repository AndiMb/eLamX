import { useAtomValue } from "jotai";
import { plyName } from "../lib/plyName";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { failureMetricAtom } from "../store/settingsAtoms";
import { METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import { checkName } from "../lib/types";
import type { StrengthVerdict } from "../lib/strengthVerdict";
import { QuantityDisplay } from "./QuantityDisplay";
import { ResultLine } from "./ResultLine";
import { failureModeLabel, useLocale, useT } from "../i18n";

/** A `strengthVerdict` in one line, for every calculation that ends in the
 *  reserve factors of the plies. */
export function StrengthLine({
  laminateId,
  result,
  about,
  unloaded,
  scope,
  stale,
}: {
  laminateId: string;
  result: StrengthVerdict;
  /** What the verdict is about, where that is not plain - the load case. */
  about?: string | null;
  /** The words for "no load", where they differ. */
  unloaded?: string;
  scope: string;
  stale: boolean;
}) {
  const t = useT();
  const locale = useLocale();
  const materials = useAtomValue(materialsByIdAtom);
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const metric = useAtomValue(failureMetricAtom);
  const line = (...detail: (string | undefined)[]) => [about, ...detail].filter(Boolean).join(" · ");
  switch (result.state) {
    case "noPlies":
      return <ResultLine tone="neutral" verdict={t("results.noPlies")} scope={scope} stale={stale} />;
    case "unloaded":
      return <ResultLine tone="neutral" verdict={unloaded ?? t("verdict.unloaded")} detail={line()} scope={scope} stale={stale} />;
    case "missingStrengths": {
      const names = result.materialIds.map((id) => materials[id]?.name ?? "?").join(", ");
      return (
        <ResultLine tone="unknown" verdict={t("verdict.unknown")} detail={line(t("verdict.missingStrengths", { names }))} scope={scope} stale={stale} />
      );
    }
    case "notANumber":
      return (
        <ResultLine
          tone="unknown"
          verdict={t("verdict.unknown")}
          detail={line(t("verdict.notANumber", { plies: result.layerNumbers.join(", ") }))}
          scope={scope}
          stale={stale}
        />
      );
    default:
      return (
        <ResultLine
          tone={result.state}
          verdict={t(result.state === "holds" ? "verdict.holds" : "verdict.fails")}
          values={
            <span className="result-value">
              {t(METRIC_LABEL_KEYS[metric])}
              <sub>{metric === "irf" ? "max" : "min"}</sub>{" "}
              <strong>
                <QuantityDisplay category="reserveFactor" value={toMetric(result.rf.minimal_reserve_factor, metric)} />
              </strong>
            </span>
          }
          detail={line(
            t(result.middle ? "strength.governingMiddle" : "verdict.governing", { ply: plyName(result.layerNumber, config, t), mode: failureModeLabel(locale, result.rf.failure_name) || "–" }),
            // The reserve factor contains the load level, so it is said here too.
            result.level === undefined || result.level === 1 ? undefined : checkName(result.criterion, result.level, t, locale),
          )}
          about={t("verdict.rfHelp")}
          scope={scope}
          stale={stale}
        />
      );
  }
}
