import { useAtomValue } from "jotai";
import { CircleDashed } from "lucide-react";
import { cutoutErrorFamily, cutoutInputFamily, cutoutStaleFamily, loadableCutoutFamily } from "../store/cutoutAtoms";
import { CUTOUT_QUANTITIES, cutoutExtremes, isUnloaded, peakOf } from "../lib/cutoutExtremes";
import { formatSignificant } from "../lib/numberFormat";
import { ResultLine } from "./ResultLine";
import { useLocale, useT } from "../i18n";

export function CutoutSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const input = useAtomValue(cutoutInputFamily(laminateId));
  const state = useAtomValue(loadableCutoutFamily(laminateId));
  const error = useAtomValue(cutoutErrorFamily(laminateId));
  const stale = useAtomValue(cutoutStaleFamily(laminateId));

  const scope = t("strength.cutout.scope");
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (state.state !== "hasData") return null;
  if (isUnloaded(input)) {
    return <ResultLine tone="neutral" icon={CircleDashed} verdict={t("strength.cutout.unloaded")} scope={scope} stale={stale} />;
  }

  const forces = [input.n_x, input.n_y, input.n_xy].some((v) => v !== 0);
  const moments = [input.m_x, input.m_y, input.m_xy].some((v) => v !== 0);
  // An unsymmetric laminate answers a force with a moment at the edge and the
  // other way round; the line names what was applied.
  const shown = CUTOUT_QUANTITIES.slice(0, 2).filter((q) => (q.id === "n_theta" ? forces : moments));
  const peaks = shown.map((quantity) => {
    const extremes = cutoutExtremes(state.data.points, quantity.id);
    return { quantity, peak: extremes && peakOf(extremes) };
  });
  if (peaks.some((p) => p.peak === null)) {
    return <ResultLine tone="unknown" verdict={t("strength.cutout.unknown")} scope={scope} stale={stale} />;
  }
  return (
    <ResultLine
      tone="neutral"
      icon={CircleDashed}
      verdict={t("strength.cutout.peak")}
      values={peaks.map(({ quantity, peak }) => (
        <span className="result-value" key={quantity.id}>
          {quantity.base}
          <sub>{quantity.sub}</sub> <strong>{formatSignificant(peak!.value, 4, locale)}</strong> {quantity.unit}
        </span>
      ))}
      detail={peaks
        .map(({ quantity, peak }) =>
          [
            peaks.length > 1 ? `${quantity.base}${quantity.sub}` : null,
            t("strength.cutout.peakAt", { angle: formatSignificant(peak!.alpha, 4, locale) }),
          ]
            .filter(Boolean)
            .join(" "),
        )
        .join(" · ")}
      scope={scope}
      stale={stale}
    />
  );
}
