import { useAtomValue } from "jotai";
import { Spline } from "lucide-react";
import {
  deformationErrorFamily,
  deformationInputFamily,
  deformationStaleFamily,
  deformationSummaryFamily,
} from "../store/deformationAtoms";
import { deflectionVerdict, hasTransverseLoad } from "../lib/deflectionVerdict";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { useQuantityFormat } from "../lib/quantityFormat";
import { ResultLine } from "./ResultLine";
import { useT } from "../i18n";

export function DeformationSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const input = useAtomValue(deformationInputFamily(laminateId));
  const summary = useAtomValue(deformationSummaryFamily(laminateId));
  const error = useAtomValue(deformationErrorFamily(laminateId));
  const stale = useAtomValue(deformationStaleFamily(laminateId));
  const lengthFormat = useQuantityFormat("thickness");

  const scope = t("plates.deflection.scope");
  if (hasBlockingCheck(plateChecks(input))) return <ResultLine tone="fails" verdict={t("results.none")} scope={scope} />;
  // The core refuses a plate without a load; that is no fault of the input.
  if (!hasTransverseLoad(input)) return <ResultLine tone="neutral" icon={Spline} verdict={t("plates.deflection.unloaded")} scope={scope} />;
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (!summary) return null;

  const result = deflectionVerdict(input, summary);
  if (!("magnitude" in result)) {
    return <ResultLine tone="unknown" verdict={t("plates.deflection.unknown")} scope={scope} stale={stale} />;
  }
  const limit = input.max_displacement_z;
  const detail = [
    limit > 0 ? t("plates.deflection.limit", { value: `${lengthFormat.entered(limit)} ${lengthFormat.unit}` }) : null,
    ...result.doubts.map((doubt) => t(`plates.deflection.reason.${doubt}`)),
  ]
    .filter(Boolean)
    .join(" · ");
  const tone = { value: "neutral", holds: "holds", fails: "fails", uncertain: "unknown" } as const;
  return (
    <ResultLine
      tone={tone[result.state]}
      icon={result.state === "value" ? Spline : undefined}
      verdict={t(result.state === "value" ? "plates.deflection" : `plates.deflection.${result.state}`)}
      values={
        <span className="result-value">
          |w|<sub>max</sub>{" "}
          <strong>{lengthFormat.compact(result.magnitude, limit > 0 ? limit : undefined)}</strong> {lengthFormat.unit}
        </span>
      }
      detail={detail || undefined}
      scope={scope}
      stale={stale}
    />
  );
}
