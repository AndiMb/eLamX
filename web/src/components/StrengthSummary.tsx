import { useAtomValue } from "jotai";
import { cltErrorFamily, cltStaleFamily, layerContributionsFamily, layerResultsFamily } from "../store/derivedAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { failureMetricAtom } from "../store/settingsAtoms";
import { METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import { strengthVerdict } from "../lib/strengthVerdict";
import { QuantityDisplay } from "./QuantityDisplay";
import { ResultLine } from "./ResultLine";
import { failureModeLabel, useLocale, useT } from "../i18n";

/** Whether the plies hold under the load case that is open - and only that,
 *  which is why the line says "Festigkeit" and names the case where there is
 *  more than one. */
export function StrengthSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const error = useAtomValue(cltErrorFamily(laminateId));
  const layers = useAtomValue(layerResultsFamily(laminateId));
  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const stale = useAtomValue(cltStaleFamily(laminateId));
  const materials = useAtomValue(materialsAtom);
  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));
  const cases = loadCasesOf(useAtomValue(laminateConfigFamily(laminateId))).length;
  const metric = useAtomValue(failureMetricAtom);

  const scope = t("verdict.scope", { name: loadCase.name });
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={error} scope={scope} />;
  if (!layers || !plies) return null;

  const result = strengthVerdict(layers, plies, Object.fromEntries(materials.map((m) => [m.id, m])));
  const about = cases > 1 ? t("verdict.loadCase", { name: loadCase.name }) : null;
  const line = (detail?: string) => [detail, about].filter(Boolean).join(" · ");
  switch (result.state) {
    case "noPlies":
      return <ResultLine tone="neutral" verdict={t("results.noPlies")} scope={scope} stale={stale} />;
    case "unloaded":
      return <ResultLine tone="neutral" verdict={t("verdict.unloaded")} detail={line()} scope={scope} stale={stale} />;
    case "missingStrengths": {
      const names = result.materialIds.map((id) => materials.find((m) => m.id === id)?.name ?? "?").join(", ");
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
          detail={line(t("verdict.governing", { nr: result.layerNumber, mode: failureModeLabel(locale, result.rf.failure_name) || "–" }))}
          scope={scope}
          stale={stale}
        />
      );
  }
}
