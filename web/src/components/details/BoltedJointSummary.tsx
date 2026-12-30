import { boltedJointDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { missingStrength, criticalText } from "./results";
import { useDetail } from "./useDetail";

export function BoltedJointSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const { data, thrown, stale } = useDetail(boltedJointDetail, laminateId);
  const what = t("joints.boltedJointModuleData.name");
  const scope = t("bolted.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  const open = missingStrength(data);
  return (
    <ReserveLine
      what={what}
      reserve={data.critical?.reserve_factor ?? null}
      complete={!open}
      detail={[criticalText(data, t), open ? t("line.missingStrengths") : null].filter(Boolean).join(" · ")}
      scope={scope}
      stale={stale}
    />
  );
}
