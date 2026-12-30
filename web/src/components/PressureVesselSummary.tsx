import { useAtomValue } from "jotai";
import {
  pressureVesselErrorFamily,
  pressureVesselInputFamily,
  pressureVesselLayersFamily,
  pressureVesselStaleFamily,
} from "../store/pressureVesselAtoms";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { strengthVerdict } from "../lib/strengthVerdict";
import { ResultLine } from "./ResultLine";
import { StrengthLine } from "./StrengthLine";
import { isTube } from "../lib/isTube";
import { lazyPage } from "../lib/lazyPage";
import { useT } from "../i18n";

const TubeSummary = lazyPage(() => import("./details/TubeSummary").then((m) => m.TubeSummary), true);

export function PressureVesselSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const error = useAtomValue(pressureVesselErrorFamily(laminateId));
  const layers = useAtomValue(pressureVesselLayersFamily(laminateId));
  const stale = useAtomValue(pressureVesselStaleFamily(laminateId));
  const input = useAtomValue(pressureVesselInputFamily(laminateId));
  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);

  if (isTube(input)) return <TubeSummary laminateId={laminateId} />;
  const scope = t("parts.vessel.scope");
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (!layers || !plies) return null;
  const result = input.pressure === 0 ? { state: "unloaded" as const } : strengthVerdict({ layer_results: layers, layer_contributions: plies }, materials);
  return <StrengthLine laminateId={laminateId} result={result} unloaded={t("parts.vessel.unloaded")} scope={scope} stale={stale} />;
}
