import { useAtomValue } from "jotai";
import type { LucideIcon } from "lucide-react";
import { METRIC_LABEL_KEYS, toMetric } from "../../lib/failureMetric";
import { detailError, errorText, isIncomplete } from "../../lib/details/messages";
import { failureMetricAtom } from "../../store/settingsAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { QuantityDisplay } from "../QuantityDisplay";
import { proofState, type ProofAnswer } from "./results";
import { ResultLine } from "../ResultLine";

/** The answer of a proof with a reserve factor, in one line. */
export function ReserveLine({
  what,
  answer,
  scope,
  stale,
}: {
  /** What was proved, "Bolzenverbindung". */
  what: string;
  answer: ProofAnswer;
  scope: string;
  stale: boolean;
}) {
  const t = useDetailT();
  const metric = useAtomValue(failureMetricAtom);
  const { reserve, detail } = answer;
  const state = proofState(answer);
  if (state === "unloaded") return <ResultLine tone="neutral" verdict={t("verdict.unloaded")} scope={scope} stale={stale} />;
  return (
    <ResultLine
      tone={state}
      verdict={t(`line.${state}`, { what })}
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
      about={t("verdict.rfHelp")}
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
