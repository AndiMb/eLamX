import { useAtomValue } from "jotai";
import { CornerDownRight } from "lucide-react";
import { loadableSpringInFamily, springInErrorFamily, springInInputFamily, springInStaleFamily } from "../store/springInAtoms";
import { lazyPage } from "../lib/lazyPage";
import { isFiniteResult } from "../lib/numberFormat";
import { cornerChange } from "../lib/springIn";
import { ResultLine } from "./ResultLine";
import { useLocale, useT } from "../i18n";

const CornerSummary = lazyPage(() => import("./details/CornerSummary").then((m) => m.CornerSummary), true);

/** With an opening moment the line is the check of the corner, unless there is
 *  nothing to check: a corner that fails must not stand behind a neutral one. */
export function SpringInSummary({ laminateId }: { laminateId: string }) {
  const { opening_moment } = useAtomValue(springInInputFamily(laminateId));
  const angle = <AngleSummary laminateId={laminateId} />;
  return opening_moment ? <CornerSummary laminateId={laminateId} otherwise={angle} /> : angle;
}

function AngleSummary({ laminateId }: { laminateId: string }) {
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
