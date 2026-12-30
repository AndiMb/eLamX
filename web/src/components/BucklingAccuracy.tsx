import { useEffect, useState } from "react";
import { useAtomValue } from "jotai";
import { bucklingInputFamily } from "../store/bucklingAtoms";
import { laminateRequestFamily } from "../store/derivedAtoms";
import { batchClient, type BatchHandle } from "../lib/batchClient";
import type { BucklingAccuracy as Accuracy } from "../lib/generated/BucklingAccuracy";
import { formatSignificant } from "../lib/numberFormat";
import { Info } from "./Info";
import { useLocale, useT } from "../i18n";

/** Long enough for a number to be typed, short enough not to be noticed. */
const SETTLE_MS = 400;

/** How far the buckling load still moves with twice the terms. It takes up to
 *  sixty times as long as the result, so it runs on the batch worker and a
 *  change of the input ends it. */
export function BucklingAccuracy({ laminateId, criticalFactor }: { laminateId: string; criticalFactor: number }) {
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
  if (known === null) return null;
  return (
    <div className="hint with-info" role="status">
      {known === undefined
        ? t("plates.accuracy.computing")
        : t("plates.accuracy", {
            m: known.m,
            n: known.n,
            change: known.change < 5e-5 ? `< ${formatSignificant(0.01, 1, locale)}` : formatSignificant(100 * known.change, 2, locale),
          })}
      <Info about={t("plates.accuracy.label")}>
        <p>{t("plates.accuracy.info")}</p>
      </Info>
    </div>
  );
}
