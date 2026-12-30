import { useAtomValue } from "jotai";
import { CircleDashed } from "lucide-react";
import { cutoutErrorFamily, cutoutInputFamily, cutoutStaleFamily, loadableCutoutFamily } from "../store/cutoutAtoms";
import { cutoutPeaks, isUnloaded } from "../lib/cutoutExtremes";
import { formatSignificant } from "../lib/numberFormat";
import { ResultLine } from "./ResultLine";
import { lazyPage } from "../lib/lazyPage";
import { useLocale, useT } from "../i18n";

const NotchSummary = lazyPage(() => import("./details/NotchSummary").then((m) => m.NotchSummary), true);

/** With the notched strength the line is that check: a hole that fails must
 *  not stand behind a neutral one. */
export function CutoutSummary({ laminateId }: { laminateId: string }) {
  const { notch } = useAtomValue(cutoutInputFamily(laminateId));
  return notch ? <NotchSummary laminateId={laminateId} /> : <EdgeSummary laminateId={laminateId} />;
}

function EdgeSummary({ laminateId }: { laminateId: string }) {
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

  const peaks = cutoutPeaks(state.data.points, input);
  if (!peaks) {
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
          <sub>{quantity.sub}</sub> <strong>{formatSignificant(peak.value, 4, locale)}</strong> {quantity.unit}
        </span>
      ))}
      detail={peaks
        .map(({ quantity, peak }) =>
          [
            peaks.length > 1 ? `${quantity.base}${quantity.sub}` : null,
            t("strength.cutout.peakAt", { angle: formatSignificant(peak.alpha, 4, locale) }),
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
