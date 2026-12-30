import { useAtomValue } from "jotai";
import type { LucideIcon } from "lucide-react";
import { METRIC_LABEL_KEYS, toMetric } from "../../lib/failureMetric";
import { detailError, errorText, isIncomplete } from "../../lib/details/messages";
import { failureMetricAtom } from "../../store/settingsAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { QuantityDisplay } from "../QuantityDisplay";
import { ResultLine } from "../ResultLine";

/** The answer of a proof with a reserve factor, in one line. */
export function ReserveLine({
  what,
  reserve,
  complete,
  detail,
  scope,
  stale,
}: {
  /** What was proved, "Bolzenverbindung". */
  what: string;
  /** The smallest reserve factor, null without any. */
  reserve: number | null;
  /** Whether everything that has to be checked was: "holds" says so. */
  complete: boolean;
  detail?: string;
  scope: string;
  stale: boolean;
}) {
  const t = useDetailT();
  const metric = useAtomValue(failureMetricAtom);
  const tone = reserve !== null && reserve < 1 ? "fails" : reserve !== null && complete ? "holds" : "unknown";
  return (
    <ResultLine
      tone={tone}
      verdict={t(`line.${tone}`, { what })}
      values={
        reserve !== null && (
          <span className="result-value">
            {t(METRIC_LABEL_KEYS[metric])}
            <sub>{metric === "irf" ? "max" : "min"}</sub>{" "}
            <strong>
              <QuantityDisplay category="reserveFactor" value={toMetric(reserve, metric)} />
            </strong>
          </span>
        )
      }
      detail={detail}
      scope={scope}
      stale={stale}
    />
  );
}

/** The line where there is no result, or not yet all it needs. */
export function FailureLine({ what, thrown, scope, icon }: { what: string; thrown: string; scope: string; icon?: LucideIcon }) {
  const t = useDetailT();
  const locale = useLocale();
  const error = detailError(thrown);
  const incomplete = isIncomplete(error);
  return (
    <ResultLine
      tone={incomplete ? "neutral" : "fails"}
      icon={incomplete ? icon : undefined}
      verdict={incomplete ? t("line.incomplete", { what }) : t("results.none")}
      detail={errorText(error, { t, locale })}
      scope={scope}
    />
  );
}
