import { bondedJointDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { bondedReserve } from "./results";
import { useDetail } from "./useDetail";

export function BondedJointSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const { data, thrown, stale } = useDetail(bondedJointDetail, laminateId);
  const what = t("joints.bondedJointModuleData.name");
  const scope = t("bonded.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  const { reserve, name, complete } = bondedReserve(data, t);
  return (
    <ReserveLine
      what={what}
      reserve={reserve}
      complete={complete}
      detail={[name, complete ? null : t("line.missingStrengths")].filter(Boolean).join(" · ")}
      scope={scope}
      stale={stale}
    />
  );
}
