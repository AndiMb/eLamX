import { tubeDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { tubeCritical } from "./results";
import { useDetail } from "./useDetail";

export function TubeSummary({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const { data, thrown, stale } = useDetail(tubeDetail, laminateId);
  const what = t("tube.name");
  const scope = t("tube.scope");
  if (thrown) return <FailureLine what={what} thrown={thrown} scope={scope} />;
  if (!data) return null;
  const { reserve_factor: reserve } = data;
  const known = reserve !== null && Number.isFinite(reserve);
  // Without the length the buckling is open, whatever the strength says.
  const length = data.notes.some((note) => note.code === "no_length");
  return (
    <ReserveLine
      what={what}
      reserve={known ? reserve : null}
      complete={!length}
      detail={[known ? tubeCritical(data, t) : null, length ? t("note.no_length") : null].filter(Boolean).join(" · ")}
      scope={scope}
      stale={stale}
    />
  );
}
