import type { StrengthVerdict } from "../../lib/strengthVerdict";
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
  const shear = useDetail(shearDetail, laminateId);
  const what = t("shear.strength");
  if (shear.thrown) return <FailureLine what={what} thrown={shear.thrown} scope={scope} />;
  if (!shear.data) return null;
  const { critical } = shear.data;
  const worst = critical === null ? null : shear.data.plies[critical];
  const between = worst?.reserve_factor ?? null;
  const known = plies.state === "holds" || plies.state === "fails";
  const inPlies = known ? plies.rf.minimal_reserve_factor : null;
  const shearGoverns = between !== null && (inPlies === null || between < inPlies);
  const governing = shearGoverns
    ? t("shear.governing", { nr: worst!.layer_number })
    : known
      ? t("verdict.governing", { nr: plies.layerNumber, mode: failureModeLabel(locale, plies.rf.failure_name) || "–" })
      : null;
  const open = shear.data.plies.some((p) => p.strength_missing);
  return (
    <ReserveLine
      what={what}
      reserve={shearGoverns ? between : inPlies}
      complete={!open && (known || plies.state === "unloaded")}
      detail={[about, governing, open ? t("line.missingStrengths") : null].filter(Boolean).join(" · ")}
      scope={scope}
      stale={stale || shear.stale}
    />
  );
}
