import { useSetAtom } from "jotai";
import { useLocation, useNavigate } from "react-router-dom";
import { addLoadCaseAtom } from "../store/laminateAtoms";
import { addAnalysisAtom, isAnalysisKind } from "../store/analysisAtoms";
import { historyStep } from "../lib/history";
import { MODULE_REGISTRY, modulePath } from "../lib/moduleRegistry";
import { availableModules } from "../modules";
import type { MenuItem } from "./Menu";
import { useT } from "../i18n";

/** What can be added to a laminate, and what can be looked at without adding
 *  anything - the two things eLamX's laminate toolbar holds. */
export function useCalculationMenu(laminateId: string): MenuItem[] {
  const t = useT();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  // On the page itself the new one becomes the address (see useOpenEntry).
  const open = (path: string) => pathname !== path && navigate(path);
  const add = useSetAtom(addAnalysisAtom);
  const addLoadCase = useSetAtom(addLoadCaseAtom);
  const others = availableModules("laminate").filter((mod) => mod.id !== "clt");

  return [
    {
      id: "clt",
      label: t("loadCase.add"),
      hint: t(MODULE_REGISTRY.clt.descriptionKey),
      icon: MODULE_REGISTRY.clt.icon,
      onSelect: () => {
        addLoadCase(laminateId);
        open(modulePath(MODULE_REGISTRY.clt, laminateId));
      },
    },
    ...others.filter((mod) => isAnalysisKind(mod.id)).map((mod): MenuItem => ({
      id: mod.id,
      label: t(mod.labelKey),
      hint: t(mod.descriptionKey),
      icon: mod.icon,
      group: mod.groupKey && t(mod.groupKey),
      onSelect: () => {
        historyStep(t("calculation.add"), () => add({ kind: mod.id, ownerId: laminateId, label: t(mod.labelKey) }));
        open(modulePath(mod, laminateId));
      },
    })),
    ...others.filter((mod) => !isAnalysisKind(mod.id)).map((mod): MenuItem => ({
      id: mod.id,
      label: t(mod.labelKey),
      icon: mod.icon,
      group: t("calculation.views"),
      onSelect: () => navigate(modulePath(mod, laminateId)),
    })),
  ];
}
