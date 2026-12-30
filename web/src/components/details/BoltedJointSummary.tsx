import { boltedJointDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { boltedAnswer } from "./results";
import { useDetail } from "./useDetail";

export function BoltedJointSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const { data, thrown, stale } = useDetail(boltedJointDetail, laminateId);
  const what = t("joints.boltedJointModuleData.name");
  const scope = t("bolted.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  return <ReserveLine what={what} answer={boltedAnswer(data, t)} scope={scope} stale={stale} />;
}
