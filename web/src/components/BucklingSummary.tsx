import { useAtomValue } from "jotai";
import { Waves } from "lucide-react";
import { bucklingErrorFamily, bucklingInputFamily, bucklingStaleFamily, bucklingSummaryFamily } from "../store/bucklingAtoms";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { formatSignificantBeside } from "../lib/numberFormat";
import { ResultLine } from "./ResultLine";
import { useLocale, useT } from "../i18n";

export function BucklingSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const summary = useAtomValue(bucklingSummaryFamily(laminateId));
  const stale = useAtomValue(bucklingStaleFamily(laminateId));
  const error = useAtomValue(bucklingErrorFamily(laminateId));
  const input = useAtomValue(bucklingInputFamily(laminateId));

  const scope = t("buckling.scope");
  if (error || hasBlockingCheck(plateChecks(input))) return <ResultLine tone="fails" verdict={t("results.none")} scope={scope} />;
  if (!summary) return null;
  if (summary.criticalFactor == null) {
    const detail = Number.isFinite(summary.reversed)
      ? t("buckling.reversed", { factor: formatSignificantBeside(summary.reversed, 1, 4, locale) })
      : undefined;
    return <ResultLine tone="neutral" icon={Waves} verdict={t("buckling.none")} detail={detail} scope={scope} stale={stale} />;
  }
  // The load flows that are applied, at buckling: the others are zero anyway.
  const applied = ([["x", input.n_x], ["y", input.n_y], ["xy", input.n_xy]] as const).flatMap(([sub, n], i) =>
    n !== 0 ? [{ sub, n, value: summary.nCrit?.[i] ?? null }] : [],
  );
  return (
    <ResultLine
      tone="neutral"
      icon={Waves}
      verdict={t("buckling.buckles")}
      values={applied.map(({ sub, n, value }) => (
        <span className="result-value" key={sub}>
          n
          <sub>
            {sub},{t("buckling.crit")}
          </sub>{" "}
          <strong>{value === null ? "–" : formatSignificantBeside(value, n, 4, locale)}</strong> N/mm
        </span>
      ))}
      detail={`λ = ${formatSignificantBeside(summary.criticalFactor, 1, 4, locale)}`}
      scope={scope}
      stale={stale}
    />
  );
}
