import type { ReactNode } from "react";
import { cornerDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { cornerAnswer } from "./results";
import { useDetail } from "./useDetail";

export function CornerSummary({ laminateId, otherwise }: { laminateId: string; otherwise: ReactNode }) {
  const t = useDetailT();
  const locale = useLocale();
  const { data, thrown, stale } = useDetail(cornerDetail, laminateId);
  const what = t("corner.title");
  const scope = t("corner.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  const answer = cornerAnswer(data, t, locale);
  if (!answer) return otherwise;
  return <ReserveLine what={what} answer={answer} scope={scope} stale={stale} />;
}
