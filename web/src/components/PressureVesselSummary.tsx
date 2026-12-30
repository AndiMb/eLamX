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
import { useT } from "../i18n";

export function PressureVesselSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const error = useAtomValue(pressureVesselErrorFamily(laminateId));
  const layers = useAtomValue(pressureVesselLayersFamily(laminateId));
  const stale = useAtomValue(pressureVesselStaleFamily(laminateId));
  const { pressure } = useAtomValue(pressureVesselInputFamily(laminateId));
  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);

  const scope = t("parts.vessel.scope");
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (!layers || !plies) return null;
  const result = pressure === 0 ? { state: "unloaded" as const } : strengthVerdict(layers, plies, materials);
  return <StrengthLine laminateId={laminateId} result={result} unloaded={t("parts.vessel.unloaded")} scope={scope} stale={stale} />;
}
