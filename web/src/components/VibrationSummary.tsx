import { useAtomValue } from "jotai";
import { Activity } from "lucide-react";
import { vibrationErrorFamily, vibrationInputFamily, vibrationStaleFamily, vibrationSummaryFamily } from "../store/vibrationAtoms";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { formatSignificant, isFiniteResult } from "../lib/numberFormat";
import { ResultLine } from "./ResultLine";
import { useLocale, useT } from "../i18n";

export function VibrationSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const input = useAtomValue(vibrationInputFamily(laminateId));
  const summary = useAtomValue(vibrationSummaryFamily(laminateId));
  const error = useAtomValue(vibrationErrorFamily(laminateId));
  const stale = useAtomValue(vibrationStaleFamily(laminateId));

  const scope = t("plates.frequency.scope");
  const checks = plateChecks(input);
  if (hasBlockingCheck(checks)) return <ResultLine tone="fails" verdict={t("results.none")} scope={scope} />;
  if (error) {
    const detail = error.includes("symmetric laminate") ? t("plates.frequency.unsymmetric") : t("coreError.plain", { message: error });
    return <ResultLine tone="fails" verdict={t("results.none")} detail={detail} scope={scope} />;
  }
  if (!summary) return null;
  if (!isFiniteResult(summary.fundamentalFrequency)) {
    return <ResultLine tone="unknown" verdict={t("plates.frequency.unknown")} scope={scope} stale={stale} />;
  }
  const doubts = [
    summary.symmetryWarning ? t("plates.deflection.reason.symmetry") : null,
    checks.length > 0 ? t("plates.deflection.reason.terms") : null,
  ].filter(Boolean);
  return (
    <ResultLine
      tone="neutral"
      icon={Activity}
      verdict={t("plates.frequency")}
      values={
        <span className="result-value">
          <strong>{formatSignificant(summary.fundamentalFrequency, 4, locale)}</strong> Hz
        </span>
      }
      detail={doubts.join(" · ") || undefined}
      scope={scope}
      stale={stale}
    />
  );
}
