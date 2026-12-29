import { useAtomValue, useSetAtom } from "jotai";
import { useNavigate } from "react-router-dom";
import { addLoadCaseAtom } from "../store/laminateAtoms";
import { ATTACHABLE_MODULES, attachModuleAtom, attachedModulesFamily } from "../store/workspaceAtoms";
import { historyStep } from "../lib/history";
import { MODULE_REGISTRY, modulePath } from "../lib/moduleRegistry";
import type { MenuItem } from "./Menu";
import { useT } from "../i18n";

/** What can be added to a laminate, and what can be looked at without adding
 *  anything - the two things eLamX's laminate toolbar holds. */
export function useCalculationMenu(laminateId: string): MenuItem[] {
  const t = useT();
  const navigate = useNavigate();
  const attached = useAtomValue(attachedModulesFamily(laminateId));
  const attach = useSetAtom(attachModuleAtom);
  const addLoadCase = useSetAtom(addLoadCaseAtom);

  return [
    {
      id: "clt",
      label: t("loadCase.add"),
      hint: t(MODULE_REGISTRY.clt.descriptionKey),
      icon: MODULE_REGISTRY.clt.icon,
      onSelect: () => {
        addLoadCase(laminateId);
        navigate(modulePath(MODULE_REGISTRY.clt, laminateId));
      },
    },
    ...ATTACHABLE_MODULES.filter((id) => !attached.includes(id)).map((id): MenuItem => {
      const mod = MODULE_REGISTRY[id];
      return {
        id,
        label: t(mod.labelKey),
        hint: t(mod.descriptionKey),
        icon: mod.icon,
        onSelect: () => {
          historyStep(t("calculation.add"), () => attach({ laminateId, moduleId: id }));
          navigate(modulePath(mod, laminateId));
        },
      };
    }),
    ...(["laminateFailure", "export"] as const).map((id): MenuItem => {
      const mod = MODULE_REGISTRY[id];
      return {
        id,
        label: t(mod.labelKey),
        icon: mod.icon,
        group: t("calculation.views"),
        onSelect: () => navigate(modulePath(mod, laminateId)),
      };
    }),
  ];
}
