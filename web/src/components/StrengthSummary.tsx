import { useAtomValue } from "jotai";
import { cltErrorFamily, cltStaleFamily } from "../store/derivedAtoms";
import { strengthVerdictFamily } from "../store/knownReservesAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf } from "../store/laminateAtoms";
import { ResultLine } from "./ResultLine";
import { StrengthLine } from "./StrengthLine";
import { useT } from "../i18n";

/** Whether the laminate holds under the load case that is open - and only
 *  that, which is why the line says "Festigkeit" and names the case where
 *  there is more than one. */
export function StrengthSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const error = useAtomValue(cltErrorFamily(laminateId));
  const result = useAtomValue(strengthVerdictFamily(laminateId));
  const stale = useAtomValue(cltStaleFamily(laminateId));
  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));
  const cases = loadCasesOf(useAtomValue(laminateConfigFamily(laminateId))).length;
  const scope = [
    t("verdict.scope", { name: loadCase.name }),
    t("strength.scope.middle"),
    loadCase.transverse ? t("strength.scope.shear") : null,
  ]
    .filter(Boolean)
    .join(" ");
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (!result) return null;
  return <StrengthLine laminateId={laminateId} result={result} about={cases > 1 ? loadCase.name : null} scope={scope} stale={stale} />;
}
