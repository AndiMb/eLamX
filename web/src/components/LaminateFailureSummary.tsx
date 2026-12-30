import { useMemo } from "react";
import { useAtomValue } from "jotai";
import { Box } from "lucide-react";
import {
  envelopeChoiceFamily,
  laminateEnvelopeRayKey,
  loadableLaminateEnvelopeRayFamily,
} from "../store/laminateEnvelopeAtoms";
import { cltErrorFamily } from "../store/derivedAtoms";
import { materialsByIdAtom, missingStrengthsFamily } from "../store/knownReservesAtoms";
import { failureMetricAtom } from "../store/settingsAtoms";
import { METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import { staleOf } from "../lib/loadable";
import { rayVerdict } from "../lib/rayVerdict";
import { shearIgnored } from "../lib/strengthText";
import { hasLoadLevel } from "../lib/criteriaList";
import { activeLoadCaseFamily, laminateConfigFamily } from "../store/laminateAtoms";
import { QuantityDisplay } from "./QuantityDisplay";
import { ResultLine, type ResultTone } from "./ResultLine";
import { useLocale, useT } from "../i18n";

/** Where the open load case lies in the failure body that is shown. */
export function LaminateFailureSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const { kind } = useAtomValue(envelopeChoiceFamily(laminateId));
  const ray = loadableLaminateEnvelopeRayFamily(laminateEnvelopeRayKey(laminateId, kind));
  const state = useAtomValue(ray);
  const stale = useAtomValue(useMemo(() => staleOf(ray), [ray]));
  const cltError = useAtomValue(cltErrorFamily(laminateId));
  const missing = useAtomValue(missingStrengthsFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);
  const metric = useAtomValue(failureMetricAtom);

  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));
  const locale = useLocale();

  const { layers } = useAtomValue(laminateConfigFamily(laminateId));
  const scope = [t("strength.body.scope"), loadCase.transverse ? shearIgnored(loadCase, t, locale) : null, kind === "final" && hasLoadLevel(layers) ? t("strength.levels.ignored") : null].filter(Boolean).join(" ");
  if (state.state === "hasError" || cltError) {
    const detail = t("coreError.plain", { message: state.state === "hasError" ? String(state.error) : cltError! });
    return <ResultLine tone="fails" verdict={t("results.none")} detail={detail} scope={scope} />;
  }
  if (state.state !== "hasData") return null;

  const { rayCase } = state.data;
  const name = rayCase.loadCase.name;
  const result = rayVerdict(state.data, missing);
  if (result.state === "noPoint") {
    const reason = rayCase.kind === "unsupported" ? t(`laminateFailure.ray.unsupported.${rayCase.reason}`, { name }) : undefined;
    return <ResultLine tone="neutral" icon={Box} verdict={t("strength.body.noPoint")} detail={reason} scope={scope} stale={stale} />;
  }
  if (result.state === "missingStrengths" || result.state === "noNumber") {
    const detail =
      result.state === "noNumber"
        ? t("strength.body.noNumber")
        : t("verdict.missingStrengths", { names: result.materialIds.map((id) => materials[id]?.name ?? "?").join(", ") });
    return <ResultLine tone="unknown" verdict={t("strength.body.unknown")} detail={detail} scope={scope} stale={stale} />;
  }
  const tone: ResultTone = result.state === "inside" ? "holds" : result.state === "outside" ? "fails" : "neutral";
  return (
    <ResultLine
      tone={tone}
      icon={tone === "neutral" ? Box : undefined}
      verdict={t(`strength.body.${result.state}`)}
      values={
        <span className="result-value">
          {t(METRIC_LABEL_KEYS[metric])}{" "}
          <strong>
            <QuantityDisplay category="reserveFactor" value={toMetric(result.rf, metric)} />
          </strong>
        </span>
      }
      detail={t("strength.body.detail", { kind: t(`strength.body.kindShort.${kind}`), nr: result.layer, name })}
      scope={scope}
      stale={stale}
    />
  );
}
