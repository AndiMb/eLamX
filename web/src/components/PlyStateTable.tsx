import { useState, type ReactNode } from "react";
import type { LayerContributionDto, LayerResultDto } from "../lib/types";
import { formatSignificant, matrixScale, withoutNoise } from "../lib/numberFormat";
import { plyStateTable } from "../lib/rawData";
import { ReserveValue } from "./ReserveValue";
import { TableActions } from "./TableActions";
import { failureModeLabel, useLocale, useT } from "../i18n";

const SYMBOLS = { stress: ["σ∥", "σ⊥", "τ"], strain: ["ε∥", "ε⊥", "γ"] } as const;

/** eLamX's table of the plies' stresses or strains in the fibre system, for
 *  the calculations that bring their own ply results. */
export function PlyStateTable({
  layers,
  plies,
  name,
  children,
}: {
  layers: readonly LayerResultDto[];
  plies: readonly LayerContributionDto[];
  /** File name of the exported table. */
  name: string;
  /** Further controls on the line above the table. */
  children?: ReactNode;
}) {
  const t = useT();
  const locale = useLocale();
  const [quantity, setQuantity] = useState<"stress" | "strain">("stress");
  // Two results on their way at different speeds: only a pair belongs together.
  if (layers.length === 0 || layers.length !== plies.length) return null;
  const scale = matrixScale(layers.flatMap((l) => [l.sss_upper[quantity], l.sss_lower[quantity]]));
  return (
    <>
      <div className="calc-stepper">
        {children && <div className="calc-steps">{children}</div>}
        <div className="segmented" role="radiogroup" aria-label={t("parts.plies.quantity")}>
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
        <TableActions table={() => plyStateTable(layers, plies, { t, locale, quantity, system: "local" })} name={name} />
      </div>
      <div className="calc-scroll">
        <table className="data-table calc-plies">
          <thead>
            <tr>
              <th>{t("layers.column.nr")}</th>
              <th className="num">{t("layers.column.angle")}</th>
              <th className="wide-only">{t("layerResults.surface")}</th>
              {SYMBOLS[quantity].map((symbol) => (
                <th className="num" key={symbol}>
                  {symbol}
                  <small>{quantity === "stress" ? "MPa" : "–"}</small>
                </th>
              ))}
              <th className="num">RF</th>
              <th className="wide-only">{t("layerResults.mode")}</th>
            </tr>
          </thead>
          <tbody>
            {layers.flatMap((layer, i) =>
              (["upper", "lower"] as const).map((side) => {
                const rf = side === "upper" ? layer.rr_upper : layer.rr_lower;
                const state = side === "upper" ? layer.sss_upper : layer.sss_lower;
                const failing = rf.minimal_reserve_factor < 1;
                return (
                  <tr key={`${layer.layer_number}-${side}`} className={failing ? `${side} failed` : side}>
                    {side === "upper" && (
                      <>
                        <td rowSpan={2}>{layer.layer_number}</td>
                        <td rowSpan={2} className="num">
                          {formatSignificant(plies[i].angle_deg, 4, locale)}°
                        </td>
                      </>
                    )}
                    <td className="wide-only">{t(side === "upper" ? "common.top" : "common.bottom")}</td>
                    {state[quantity].map((value, k) => (
                      <td className="num" key={k}>
                        {formatSignificant(withoutNoise(value, scale), 4, locale)}
                      </td>
                    ))}
                    <td className={failing ? "num failing" : "num"}>
                      <ReserveValue value={rf.minimal_reserve_factor} />
                    </td>
                    <td className="wide-only">{failureModeLabel(locale, rf.failure_name) || "–"}</td>
                  </tr>
                );
              }),
            )}
          </tbody>
        </table>
      </div>
    </>
  );
}
