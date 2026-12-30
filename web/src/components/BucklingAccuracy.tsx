import { useEffect, useState } from "react";
import { useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import { bucklingInputFamily } from "../store/bucklingAtoms";
import { laminateRequestFamily } from "../store/derivedAtoms";
import { batchClient, type BatchHandle } from "../lib/batchClient";
import { accuracyText } from "../lib/bucklingAccuracy";
import type { BucklingAccuracy as Accuracy } from "../lib/generated/BucklingAccuracy";
import { Info } from "./Info";
import { useLocale, useT } from "../i18n";

/** Long enough for a number to be typed, short enough not to be noticed. */
const SETTLE_MS = 400;

/** How far the buckling load still moves with better functions. That takes
 *  many times as long as the result, so it runs on the batch worker while the
 *  result is shown, and a change of the input ends it. `criticalFactor`: null
 *  for a plate that does not buckle - with too few terms it only seems so. */
export function BucklingAccuracy({ laminateId, criticalFactor }: { laminateId: string; criticalFactor: number | null }) {
  const t = useT();
  const locale = useLocale();
  const { laminate, materials } = useAtomValue(laminateRequestFamily(laminateId));
  const input = useAtomValue(bucklingInputFamily(laminateId));
  const request = JSON.stringify({ laminate, materials, input, critical_factor: criticalFactor });
  const [answer, setAnswer] = useState<{ request: string; accuracy: Accuracy | null } | null>(null);

  useEffect(() => {
    let job: BatchHandle | null = null;
    const timer = setTimeout(() => {
      job = batchClient.run({ kind: "call", fn: "compute_buckling_accuracy", args: [request] });
      job.promise.then(
        (json) => setAnswer({ request, accuracy: json ? (JSON.parse(json) as Accuracy | null) : null }),
        // Without this estimate the result still stands as it is.
        () => undefined,
      );
    }, SETTLE_MS);
    return () => {
      clearTimeout(timer);
      job?.cancel();
    };
  }, [request]);

  const known = answer?.request === request ? answer.accuracy : undefined;
  if (known === null || (known === undefined && criticalFactor === null)) return null;
  const bad = known?.inaccurate;
  return (
    <div className={bad ? "warning with-info" : "hint with-info"} role="status">
      {bad && <TriangleAlert size={14} aria-hidden="true" />}
      {known === undefined ? t("plates.accuracy.computing") : accuracyText(known, input.ansatz ?? "beam", t, locale)}
      <Info about={t("plates.accuracy.label")}>
        <p>{t("plates.accuracy.info")}</p>
        <p>{t("plates.accuracy.info.beam")}</p>
      </Info>
    </div>
  );
}
