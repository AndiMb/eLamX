import { useAtomValue } from "jotai";
import type { StrengthVerdict } from "../../lib/strengthVerdict";
import { shearVerdict } from "../../lib/details/shear";
import { plyName } from "../../lib/plyName";
import { laminateConfigFamily } from "../../store/laminateAtoms";
import { shearDetail } from "../../store/detailAtoms";
import { failureModeLabel, useLocale } from "../../i18n";
import { useDetailT } from "../../i18n/details";
import { FailureLine, ReserveLine } from "./ReserveLine";
import { useDetail } from "./useDetail";

/** The strength of a load case with transverse forces: the plies and the shear
 *  between them, whichever is worse. */
export function ShearSummary({
  laminateId,
  plies,
  about,
  scope,
  stale,
}: {
  laminateId: string;
  /** What the ply calculation says. */
  plies: StrengthVerdict;
  about: string | null;
  scope: string;
  stale: boolean;
}) {
  const t = useDetailT();
  const locale = useLocale();
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const shear = useDetail(shearDetail, laminateId);
  const what = t("shear.strength");
  if (shear.thrown) return <FailureLine what={what} thrown={shear.thrown} scope={scope} />;
  if (!shear.data) return null;
  const verdict = shearVerdict(plies, shear.data);
  const governing = verdict.shear
    ? t("shear.governing", { ply: plyName(verdict.shear.layer_number, config, t) })
    : plies.state === "holds" || plies.state === "fails"
      ? t(plies.middle ? "strength.governingMiddle" : "verdict.governing", {
          ply: plyName(plies.layerNumber, config, t),
          mode: failureModeLabel(locale, plies.rf.failure_name) || "–",
        })
      : null;
  return (
    <ReserveLine
      what={what}
      answer={{
        reserve: verdict.reserve,
        complete: verdict.state !== "unknown",
        detail: [about, governing, verdict.strengthMissing ? t("line.missingStrengths") : null].filter(Boolean).join(" · "),
      }}
      scope={`${scope} ${t("shear.scope")}`}
      stale={stale || shear.stale}
    />
  );
}
