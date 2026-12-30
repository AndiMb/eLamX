import { useAtomValue } from "jotai";
import { cltErrorFamily, cltStaleFamily, layerContributionsFamily, layerResultsFamily } from "../store/derivedAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf } from "../store/laminateAtoms";
import { strengthVerdict } from "../lib/strengthVerdict";
import { ResultLine } from "./ResultLine";
import { StrengthLine } from "./StrengthLine";
import { useT } from "../i18n";

/** Whether the plies hold under the load case that is open - and only that,
 *  which is why the line says "Festigkeit" and names the case where there is
 *  more than one. */
export function StrengthSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const error = useAtomValue(cltErrorFamily(laminateId));
  const layers = useAtomValue(layerResultsFamily(laminateId));
  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const stale = useAtomValue(cltStaleFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);
  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));
  const cases = loadCasesOf(useAtomValue(laminateConfigFamily(laminateId))).length;

  const scope = t("verdict.scope", { name: loadCase.name });
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (!layers || !plies) return null;
  return (
    <StrengthLine
      laminateId={laminateId}
      result={strengthVerdict(layers, plies, materials)}
      about={cases > 1 ? loadCase.name : null}
      scope={scope}
      stale={stale}
    />
  );
}
