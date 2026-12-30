import { useAtomValue } from "jotai";
import { tubeDetail } from "../../store/detailAtoms";
import { pressureVesselInputFamily } from "../../store/pressureVesselAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { tubeAnswer } from "./results";
import { useDetail } from "./useDetail";

export function TubeSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const input = useAtomValue(pressureVesselInputFamily(laminateId));
  const { data, thrown, stale } = useDetail(tubeDetail, laminateId);
  const what = t("tube.name");
  const scope = t("tube.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  return <ReserveLine what={what} answer={tubeAnswer(data, input, t)} scope={scope} stale={stale} />;
}
