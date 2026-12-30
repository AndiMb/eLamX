import { useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import {
  lastPlyFailureErrorFamily,
  lastPlyFailureInputFamily,
  lastPlyFailureStaleFamily,
  loadableLastPlyFailureFamily,
} from "../store/lastPlyFailureAtoms";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { lpfVerdict } from "../lib/lpfVerdict";
import { shearIgnored } from "../lib/strengthText";
import { hasLoadLevel } from "../lib/criteriaList";
import { activeLoadCaseFamily, laminateConfigFamily } from "../store/laminateAtoms";
import { QuantityDisplay } from "./QuantityDisplay";
import { ResultLine } from "./ResultLine";
import { failureModeLabel, useLocale, useT } from "../i18n";

const VERDICT = {
  holds: { tone: "holds", icon: undefined, key: "strength.lpf.noFailure" },
  firstPly: { tone: "neutral", icon: TriangleAlert, key: "strength.lpf.firstPly" },
  fails: { tone: "fails", icon: undefined, key: "strength.lpf.final" },
} as const;

export function LastPlyFailureSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const input = useAtomValue(lastPlyFailureInputFamily(laminateId));
  const state = useAtomValue(loadableLastPlyFailureFamily(laminateId));
  const error = useAtomValue(lastPlyFailureErrorFamily(laminateId));
  const stale = useAtomValue(lastPlyFailureStaleFamily(laminateId));
  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);

  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));

  const { layers } = useAtomValue(laminateConfigFamily(laminateId));
  const scope = [t("strength.lpf.scope"), loadCase.transverse ? shearIgnored(loadCase, t, locale) : null, hasLoadLevel(layers) ? t("strength.levels.ignored") : null].filter(Boolean).join(" ");
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (state.state !== "hasData" || !plies) return null;

  const result = lpfVerdict(state.data, input, plies, materials);
  switch (result.state) {
    case "unloaded":
      return <ResultLine tone="neutral" verdict={t("strength.lpf.unloaded")} scope={scope} stale={stale} />;
    case "missingStrengths":
      return (
        <ResultLine
          tone="unknown"
          verdict={t("strength.lpf.unknown")}
          detail={t("verdict.missingStrengths", { names: result.materialIds.map((id) => materials[id]?.name ?? "?").join(", ") })}
          scope={scope}
          stale={stale}
        />
      );
    case "notANumber":
      return (
        <ResultLine tone="unknown" verdict={t("strength.lpf.unknown")} detail={t("strength.lpf.nan")} scope={scope} stale={stale} />
      );
  }
  const { tone, icon, key } = VERDICT[result.state];
  return (
    <ResultLine
      tone={tone}
      icon={icon}
      verdict={t(key)}
      values={(["first", "last"] as const).map((which) => (
        <span className="result-value" key={which}>
          RF<sub>{t(which === "first" ? "strength.lpf.rfFirst" : "strength.lpf.rfLast")}</sub>{" "}
          <strong>
            <QuantityDisplay category="reserveFactor" value={result[which]} />
          </strong>
        </span>
      ))}
      detail={t("strength.lpf.detail", { nr: result.layerNumber, mode: failureModeLabel(locale, result.failureName) || "–" })}
      scope={scope}
      stale={stale}
    />
  );
}
