import { profileDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { profileCritical } from "./results";
import { useDetail } from "./useDetail";

export function ProfileSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const { data, thrown, stale } = useDetail(profileDetail, laminateId);
  const what = t("profile.profileModuleData.name");
  const scope = t("profile.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  const complete = !data.walls.some((w) => w.strength_missing);
  return (
    <ReserveLine
      what={what}
      reserve={data.critical?.reserve_factor ?? null}
      complete={complete}
      detail={[profileCritical(data, t), complete ? null : t("line.missingStrengths")].filter(Boolean).join(" · ")}
      scope={scope}
      stale={stale}
    />
  );
}
