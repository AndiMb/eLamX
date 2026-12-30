import { noteText } from "../../lib/details/messages";
import { notchDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { ResultLine } from "../ResultLine";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { notchAnswer } from "./results";
import { useDetail } from "./useDetail";

export function NotchSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const { data, thrown, stale } = useDetail(notchDetail, laminateId);
  const what = t("notch.title");
  const scope = t("notch.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  const answer = notchAnswer(data);
  if (!answer) return <ResultLine tone="neutral" verdict={t("strength.cutout.unloaded")} scope={scope} stale={stale} />;
  // Where the hole is stressed more elsewhere, the reserve factor may be too large.
  const doubt = data.notes.find((note) => note.code === "off_axis_peak");
  return <ReserveLine what={what} answer={doubt ? { ...answer, detail: noteText(doubt, { t, locale }) } : answer} scope={scope} stale={stale} />;
}
