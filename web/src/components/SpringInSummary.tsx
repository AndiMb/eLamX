import { useAtomValue } from "jotai";
import { CornerDownRight } from "lucide-react";
import { loadableSpringInFamily, springInErrorFamily, springInStaleFamily } from "../store/springInAtoms";
import { isFiniteResult } from "../lib/numberFormat";
import { cornerChange } from "../lib/springIn";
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
  const { change, inner } = cornerChange(state.data, t, locale);
  return (
    <ResultLine
      tone="neutral"
      icon={CornerDownRight}
      verdict={change}
      detail={t("parts.springIn.detail", { angle: inner })}
      scope={scope}
      stale={stale}
    />
  );
}
