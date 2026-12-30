import { useAtomValue } from "jotai";
import { CornerDownRight } from "lucide-react";
import { loadableSpringInFamily, springInErrorFamily, springInStaleFamily } from "../store/springInAtoms";
import { formatSignificant, isFiniteResult } from "../lib/numberFormat";
import { ResultLine } from "./ResultLine";
import { useLocale, useT } from "../i18n";

export function SpringInSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const state = useAtomValue(loadableSpringInFamily(laminateId));
  const error = useAtomValue(springInErrorFamily(laminateId));
  const stale = useAtomValue(springInStaleFamily(laminateId));

  const scope = t("parts.springIn.scope");
  if (error) {
    const detail = error.includes("symmetric laminate") ? t("parts.springIn.unsymmetric") : t("coreError.plain", { message: error });
    return <ResultLine tone="fails" verdict={t("results.none")} detail={detail} scope={scope} />;
  }
  if (state.state !== "hasData") return null;
  const { delta_angle, final_angle } = state.data;
  if (!isFiniteResult(delta_angle) || !isFiniteResult(final_angle)) {
    return <ResultLine tone="unknown" verdict={t("parts.springIn.unknown")} scope={scope} stale={stale} />;
  }
  return (
    <ResultLine
      tone="neutral"
      icon={CornerDownRight}
      verdict={t("parts.springIn.change")}
      values={
        <span className="result-value">
          <strong>
            {delta_angle > 0 ? "+" : ""}
            {formatSignificant(delta_angle, 4, locale)}
          </strong>
          °
        </span>
      }
      detail={t("parts.springIn.detail", { angle: formatSignificant(final_angle, 5, locale) })}
      scope={scope}
      stale={stale}
    />
  );
}
