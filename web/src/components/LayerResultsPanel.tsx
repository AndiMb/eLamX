import { Fragment, memo, useEffect, useMemo, useRef, useState } from "react";
import { atom, useAtomValue } from "jotai";
import { Crosshair, TriangleAlert } from "lucide-react";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { knownReservesFamily, materialsByIdAtom } from "../store/knownReservesAtoms";
import { failureMetricAtom } from "../store/settingsAtoms";
import { checkName } from "../lib/types";
import { criticalLayerIndex, governingSurface, isFailing, METRIC_LABEL_KEYS, toMetric } from "../lib/failureMetric";
import { formatSignificant, matrixScale, withoutNoise } from "../lib/numberFormat";
import { plyPlaces, plyStateTable } from "../lib/rawData";
import { strengthDetail } from "../store/detailAtoms";
import { QuantityDisplay } from "./QuantityDisplay";
import { ReserveValue } from "./ReserveValue";
import { LayerDetailPanel } from "./LayerDetailPanel";
import { MetricToggle } from "./MetricToggle";
import { CriterionMatrix } from "./CriterionMatrix";
import { TableActions } from "./TableActions";
import { Panel } from "./Panel";
import { reserveFactorNotes } from "../lib/reserveFactorNotes";
import { failureModeLabel, useLocale, useT } from "../i18n";

const NOTHING = atom({ state: "hasData" as const, data: null });
const SYMBOLS = { stress: ["σ∥", "σ⊥", "τ"], strain: ["ε∥", "ε⊥", "γ"] } as const;

/**
 * eLamX's ply table: stresses or strains in the fibre system, two rows per
 * ply for its upper and lower surface, the reserve factor beside them.
 *
 * It stays a table on a phone. As cards, sixteen plies were 2800 px and no
 * two plies could be compared; the columns a phone has no room for (z, mode,
 * criterion) are behind a tap on the ply.
 */
export const LayerResultsPanel = memo(function LayerResultsPanel({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const known = useAtomValue(knownReservesFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);
  const contributions = useAtomValue(layerContributionsFamily(laminateId));
  const metric = useAtomValue(failureMetricAtom);
  const [quantity, setQuantity] = useState<"stress" | "strain">("stress");
  const [selected, setSelected] = useState<number | null>(null);
  const detail = useRef<HTMLDivElement>(null);

  // The detail opens under the table, which on a phone is out of sight.
  useEffect(() => {
    if (selected !== null) detail.current?.scrollIntoView({ block: "nearest" });
  }, [selected]);

  // Plies whose middle was asked for; a request of its own, and only then.
  const [middle, setMiddle] = useState(false);
  const strength = useAtomValue(useMemo(() => (middle ? strengthDetail.result(laminateId) : NOTHING), [middle, laminateId]));
  const middles = strength.state === "hasData" ? strength.data?.layers : undefined;

  const results = useMemo(() => {
    const layers = known?.layers;
    return middles && layers && middles.length === layers.length ? layers.map((layer, i) => ({ ...layer, middle: middles[i].middle })) : layers;
  }, [known, middles]);
  if (!known || !results || !contributions || results.length === 0) return null;
  const critical = criticalLayerIndex(results);
  const lowest = Math.min(...results.map((r) => r.middle?.rr.minimal_reserve_factor ?? Infinity).filter((rf) => !Number.isNaN(rf)));
  // Between the surfaces a ply may be worse than at both of them.
  const inMiddle = critical >= 0 && lowest < governingSurface(results[critical]).rf.minimal_reserve_factor;
  const scale = matrixScale(results.flatMap((r) => [r.sss_upper[quantity], r.sss_lower[quantity]]));

  return (
    <Panel
      className="ply-results"
      title={t("layerResults.title")}
      tools={
        <>
          <div className="segmented" role="radiogroup" aria-label={t("layerResults.quantity")}>
            {(["stress", "strain"] as const).map((value) => (
              <button
                key={value}
                type="button"
                role="radio"
                aria-checked={quantity === value}
                className={quantity === value ? "active" : undefined}
                onClick={() => setQuantity(value)}
              >
                {t(`layerResults.${value}`)}
              </button>
            ))}
          </div>
          <div className="segmented">
            <button type="button" aria-pressed={middle} className={middle ? "active" : undefined} onClick={() => setMiddle(!middle)}>
              {t("strength.middle")}
            </button>
          </div>
          <MetricToggle />
          <TableActions
            table={() => plyStateTable(results, contributions, { t, locale, quantity, system: "local" })}
            name="lagenergebnisse"
          />
        </>
      }
    >
      <table className="data-table ply-table">
        <thead>
          <tr>
            <th>{t("layers.column.nr")}</th>
            <th className="num">{t("layers.column.angle")}</th>
            <th className="num wide-only">z [mm]</th>
            {SYMBOLS[quantity].map((symbol) => (
              <th className="num" key={symbol}>
                {symbol}
                <small>{quantity === "stress" ? "MPa" : "–"}</small>
              </th>
            ))}
            <th className="num">{t(METRIC_LABEL_KEYS[metric])}</th>
            <th className="wide-only">{t("layerResults.mode")}</th>
            <th className="wide-only widest-only">{t("layerResults.criterion")}</th>
          </tr>
        </thead>
        <tbody>
          {results.map((r, index) => {
            const ply = contributions[index];
            const governing = governingSurface(r).position;
            return (
              <Fragment key={r.layer_number}>
                {plyPlaces(r).map(({ side, offset, local: state, rf, governing: criterion, level }, _, places) => {
                  const shown = toMetric(rf.minimal_reserve_factor, metric);
                  const decides = inMiddle
                    ? side === "middle" && rf.minimal_reserve_factor === lowest
                    : index === critical && side === governing && !Number.isNaN(rf.minimal_reserve_factor);
                  const className = [
                    side,
                    decides ? "critical" : null,
                    rf.minimal_reserve_factor < 1 ? "failed" : null,
                    index === selected ? "selected" : null,
                  ]
                    .filter(Boolean)
                    .join(" ");
                  return (
                    <tr key={side} className={className} onClick={() => setSelected((s) => (s === index ? null : index))}>
                      {side === "upper" && (
                        <>
                          <td rowSpan={places.length}>
                            <button
                              type="button"
                              className="ply-open"
                              aria-expanded={index === selected}
                              aria-label={t("layerResults.open", { nr: r.layer_number })}
                            >
                              {r.layer_number}
                            </button>
                          </td>
                          <td rowSpan={places.length} className="num">
                            <QuantityDisplay category="angle" value={ply.angle_deg} />
                          </td>
                        </>
                      )}
                      <td className="num wide-only">
                        {formatSignificant(ply.zm + (offset * ply.thickness) / 2, 4, locale)}
                      </td>
                      {state[quantity].map((value, i) => (
                        <td className="num" key={i}>
                          {formatSignificant(withoutNoise(value, scale), 4, locale)}
                        </td>
                      ))}
                      <td className={isFailing(shown, metric) ? "num metric-value failing" : "num metric-value"}>
                        {decides && <Crosshair size={13} aria-label={t("layerResults.critical")} />}
                        <ReserveValue value={shown} />
                      </td>
                      <td className="wide-only">{failureModeLabel(locale, rf.failure_name) || "–"}</td>
                      <td className="wide-only widest-only">
                        {checkName(criterion, level, t, locale)}
                      </td>
                    </tr>
                  );
                })}
              </Fragment>
            );
          })}
        </tbody>
      </table>
      {known.missing.length > 0 && (
        <p className="hint">{t("verdict.missingStrengths", { names: known.missing.map((id) => materials[id]?.name ?? "?").join(", ") })}</p>
      )}
      {reserveFactorNotes(results, t).map((note) => (
        <p key={note} className="hint unsupported">
          <TriangleAlert size={12} aria-hidden="true" /> {note}
        </p>
      ))}
      <p className="hint">{t("layerResults.hint")}</p>
      <CriterionMatrix laminateId={laminateId} />
      <div ref={detail}>
        {selected !== null && selected < results.length && (
          <LayerDetailPanel laminateId={laminateId} index={selected} onClose={() => setSelected(null)} />
        )}
      </div>
    </Panel>
  );
});
