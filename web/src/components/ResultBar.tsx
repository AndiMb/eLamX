import { useSyncExternalStore } from "react";
import { useAtomValue } from "jotai";
import { Check, LoaderCircle, TriangleAlert, Waves } from "lucide-react";
import { cltErrorFamily, layerResultsFamily } from "../store/derivedAtoms";
import { bucklingErrorFamily, bucklingInputFamily, bucklingSummaryFamily } from "../store/bucklingAtoms";
import { failureMetricAtom } from "../store/settingsAtoms";
import { criticalLayerIndex, governingSurface, METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { formatSignificant } from "../lib/numberFormat";
import { coreBusy } from "../lib/wasm";
import type { ModuleType } from "../lib/moduleRegistry";
import { QuantityDisplay } from "./QuantityDisplay";
import { failureModeLabel, useLocale, useT } from "../i18n";

/**
 * The answer, always in sight: it replaces the "Berechnen" button. Every
 * change is calculated at once, and because this never scrolls away, the
 * effect of a change is seen where the change is made - on the layup page as
 * well as beside the loads.
 */
export function ResultBar({
  laminateId,
  moduleId,
  docked = false,
}: {
  laminateId: string;
  /** Null on the layup page, which shows the strength result. */
  moduleId: ModuleType | null;
  /** At the lower edge of the screen, above the bottom bar. */
  docked?: boolean;
}) {
  const t = useT();
  const busy = useSyncExternalStore(coreBusy.subscribe, coreBusy.get);
  const content =
    moduleId === null || moduleId === "clt" ? (
      <Strength laminateId={laminateId} />
    ) : moduleId === "buckling" ? (
      <Buckling laminateId={laminateId} />
    ) : null;
  if (!content) return null;

  return (
    <div className={docked ? "result-bar docked" : "result-bar"} role="status">
      {content}
      {busy && (
        <span className="result-busy">
          <LoaderCircle size={14} aria-hidden="true" /> {t("results.computing")}
        </span>
      )}
    </div>
  );
}

function Strength({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const error = useAtomValue(cltErrorFamily(laminateId));
  const layers = useAtomValue(layerResultsFamily(laminateId));
  const metric = useAtomValue(failureMetricAtom);

  if (error) return <span className="result-verdict fails">{t("results.none")}</span>;
  if (!layers || layers.length === 0) return <span className="result-detail">{t("results.noPlies")}</span>;

  const ply = layers[criticalLayerIndex(layers)];
  const { rf } = governingSurface(ply);
  const holds = rf.minimal_reserve_factor >= 1;
  return (
    <>
      <span className={holds ? "result-verdict holds" : "result-verdict fails"}>
        {holds ? <Check size={16} aria-hidden="true" /> : <TriangleAlert size={16} aria-hidden="true" />}
        {t(holds ? "verdict.holds" : "verdict.fails")}
      </span>
      <span className="result-value">
        {t(METRIC_LABEL_KEYS[metric])}
        <sub>min</sub> <strong><QuantityDisplay category="reserveFactor" value={toMetric(rf.minimal_reserve_factor, metric)} /></strong>
      </span>
      <span className="result-detail">
        {t("verdict.governing", { nr: ply.layer_number, mode: failureModeLabel(locale, rf.failure_name) || "–" })}
      </span>
    </>
  );
}

function Buckling({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const summary = useAtomValue(bucklingSummaryFamily(laminateId));
  const error = useAtomValue(bucklingErrorFamily(laminateId));
  const input = useAtomValue(bucklingInputFamily(laminateId));

  if (error || hasBlockingCheck(plateChecks(input))) return <span className="result-verdict fails">{t("results.none")}</span>;
  if (!summary) return null;
  if (summary.criticalFactor == null) return <span className="result-detail">{t("buckling.none")}</span>;
  // The load flows that are applied, at buckling: the others are zero anyway.
  const applied = ([["x", input.n_x], ["y", input.n_y], ["xy", input.n_xy]] as const).flatMap(([sub, n], i) =>
    n !== 0 ? [{ sub, value: summary.nCrit?.[i] ?? null }] : [],
  );
  return (
    <>
      <span className="result-verdict neutral">
        <Waves size={16} aria-hidden="true" /> {t("buckling.buckles")}
      </span>
      {applied.map(({ sub, value }) => (
        <span className="result-value" key={sub}>
          n<sub>{sub},{t("buckling.crit")}</sub> <strong>{value === null ? "–" : formatSignificant(value, 4, locale)}</strong> N/mm
        </span>
      ))}
      <span className="result-detail">λ = {formatSignificant(summary.criticalFactor, 4, locale)}</span>
    </>
  );
}
