import { useAtomValue } from "jotai";
import { profileDetail, profileInputFamily } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { profileAnswer } from "./results";
import { useDetail } from "./useDetail";

export function ProfileSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const input = useAtomValue(profileInputFamily(laminateId));
  const { data, thrown, stale } = useDetail(profileDetail, laminateId);
  const what = t("profile.profileModuleData.name");
  const scope = t("profile.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  return <ReserveLine what={what} answer={profileAnswer(data, input, t)} scope={scope} stale={stale} />;
}
