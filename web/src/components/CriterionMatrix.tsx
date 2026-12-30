import { memo } from "react";
import { criterionMatrixFormula, howProps } from "../lib/formulas";
import { useAtomValue } from "jotai";
import { CircleDot } from "lucide-react";
import { knownReservesFamily } from "../store/knownReservesAtoms";
import { failureMetricAtom } from "../store/settingsAtoms";
import { checkName } from "../lib/types";
import { isFailing, METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import { ReserveValue } from "./ReserveValue";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { useLocale, useT } from "../i18n";
import { criterionMatrixTable, governingCheck, matrixChecks, matrixReserve } from "../lib/tables";
import { TableActions } from "./TableActions";

// Every criterion's own reserve factor per ply (F2.3): the plies as rows, all
// criteria any ply is checked against as columns, the one that governs the
// ply marked. It answers "why this criterion" - which the ply table, showing
// only the minimum, cannot.
//
// Straight from the core's `by_criterion` (N4): each cell is that criterion's
// smaller surface value, the same minimum the core takes per criterion. Shown
// only when some ply has more than one criterion; with one each, the matrix
// would be the ply table again.

export const CriterionMatrix = memo(function CriterionMatrix({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const layerResults = useAtomValue(knownReservesFamily(laminateId))?.layers;
  const metric = useAtomValue(failureMetricAtom);
  if (!layerResults || !layerResults.some((l) => l.by_criterion.length > 0)) return null;

  const checks = matrixChecks(layerResults);

  // The worked example for "how": the ply with the most criteria.
  const how = criterionMatrixFormula(layerResults, { t, locale })!;

  return (
    <details className="criterion-matrix">
      <summary>{t("criterionMatrix.title")}</summary>
      <div className="table-toolbar">
        <TableActions table={() => criterionMatrixTable(layerResults, { metric, t, locale })} name="kriterienmatrix" />
      </div>
      <div className="responsive-table-scroll">
        <table className="data-table layer-results-table criterion-matrix-table">
          <caption className="visually-hidden">
            {t("criterionMatrix.caption", { metric: t(METRIC_LABEL_KEYS[metric]) })}
          </caption>
          <thead>
            <tr>
              <th scope="col">{t("layers.column.nr")}</th>
              {checks.map((check) => (
                <th key={check.key} scope="col" className="numeric">
                  {checkName(check.id, check.level, t, locale)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {layerResults.map((layer) => {
              const governs = governingCheck(layer).key;
              return (
                <tr key={layer.layer_number}>
                  <th scope="row">{layer.layer_number}</th>
                  {checks.map(({ key: id }) => {
                    const rf = matrixReserve(layer, id);
                    if (rf === null) {
                      return (
                        <td key={id} className="numeric muted" aria-label={t("criterionMatrix.notChecked")}>
                          –
                        </td>
                      );
                    }
                    const shown = toMetric(rf, metric);
                    const isGoverning = id === governs && !Number.isNaN(rf);
                    const classes = ["numeric", isGoverning ? "governing" : null, isFailing(shown, metric) ? "failing" : null]
                      .filter(Boolean)
                      .join(" ");
                    return (
                      <td key={id} className={classes}>
                        {isGoverning && (
                          <CircleDot size={11} className="governing-mark" aria-label={t("criterionMatrix.governing")} />
                        )}
                        <ReserveValue value={shown} />
                      </td>
                    );
                  })}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="hint">
        <CircleDot size={11} aria-hidden="true" /> {t("criterionMatrix.hint")}
      </p>
      <HowWasThisComputed
        {...howProps(how)}
      >
        <p className="hint">{t("criterionMatrix.howHint")}</p>
      </HowWasThisComputed>
    </details>
  );
});
