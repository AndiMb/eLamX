import { useAtomValue } from "jotai";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { activeAnalysisIndex, analysesOf } from "../store/analysisAtoms";
import { useT } from "../i18n";

/** What the open analysis is called: its own name, or the module's. */
export function useAnalysisName(kind: ModuleType): string {
  const t = useT();
  const entries = useAtomValue(analysesOf(kind));
  const active = useAtomValue(activeAnalysisIndex(kind));
  return entries[active]?.name || t(MODULE_REGISTRY[kind].labelKey);
}
