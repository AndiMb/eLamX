import { useStore } from "jotai";
import { useNavigate } from "react-router-dom";
import { Copy, Trash2 } from "lucide-react";
import { addAnalysisAtom, analysesOf, removeAnalysisAtom, renameAnalysisAtom, selectAnalysisAtom, type AnalysisRef } from "../store/analysisAtoms";
import { historyStep } from "../lib/history";
import { MODULE_REGISTRY, modulePath } from "../lib/moduleRegistry";
import type { MenuItem } from "./Menu";
import { useT } from "../i18n";

/** What can be done with one calculation, for its row in the tree. */
export function useCalculationActions() {
  const t = useT();
  const store = useStore();
  const navigate = useNavigate();
  return ({ kind, ownerId, index }: AnalysisRef) => {
    const mod = MODULE_REGISTRY[kind];
    const path = modulePath(mod, ownerId);
    const actions: MenuItem[] = [
      {
        id: "copy",
        label: t("calculation.copy"),
        icon: Copy,
        onSelect: () => {
          historyStep(t("calculation.copy"), () =>
            store.set(addAnalysisAtom, { kind, ownerId, label: t(mod.labelKey), from: index }),
          );
          navigate(path);
        },
      },
      {
        id: "delete",
        label: t("calculation.remove"),
        icon: Trash2,
        danger: true,
        onSelect: () => {
          historyStep(t("calculation.remove"), () => store.set(removeAnalysisAtom, { kind, ownerId, index }));
          // Another of the kind may be left to look at; else the page is empty.
          if (store.get(analysesOf(kind, ownerId)).length === 0) navigate(ownerId ? `/laminates/${ownerId}` : "/");
        },
      },
    ];
    return {
      to: path,
      icon: mod.icon,
      actions,
      onOpen: () => store.set(selectAnalysisAtom, { kind, ownerId, index }),
      onRename: (name: string) =>
        historyStep(t("calculation.rename"), () => store.set(renameAnalysisAtom, { kind, ownerId, index, name })),
    };
  };
}
