import { useAtomValue } from "jotai";
import { cltErrorFamily, cltStaleFamily, layerContributionsFamily, layerResultsFamily } from "../store/derivedAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf } from "../store/laminateAtoms";
import { strengthVerdict } from "../lib/strengthVerdict";
import { ResultLine } from "./ResultLine";
import { StrengthLine } from "./StrengthLine";
import { lazyPage } from "../lib/lazyPage";
import { useT } from "../i18n";

const ShearSummary = lazyPage(() => import("./details/ShearSummary").then((m) => m.ShearSummary), true);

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
  const result = strengthVerdict(layers, plies, materials);
  const about = cases > 1 ? loadCase.name : null;
  // Transverse forces are part of the load case: without the shear between the
  // plies "holds" would say too much.
  if (loadCase.transverse) return <ShearSummary laminateId={laminateId} plies={result} about={about} scope={scope} stale={stale} />;
  return <StrengthLine result={result} about={about} scope={scope} stale={stale} />;
}
