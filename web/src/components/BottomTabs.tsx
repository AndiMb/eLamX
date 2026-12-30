import { Link, useLocation } from "react-router-dom";
import { useAtomValue } from "jotai";
import { Calculator, FileSearch, FolderTree, Layers, type LucideIcon } from "lucide-react";
import { placeAtom } from "../store/workspaceAtoms";
import { MODULE_REGISTRY, modulePath } from "../lib/moduleRegistry";
import { useT, type MessageKey } from "../i18n";

/** The path through a calculation as the four things under the thumb:
 *  the project, the laminate, its calculation, the numbers behind it. */
export function BottomTabs() {
  const t = useT();
  const { pathname, search } = useLocation();
  const place = useAtomValue(placeAtom);
  const layup = place && `/laminates/${place.laminateId}`;
  const calculation = place && modulePath(MODULE_REGISTRY[place.moduleId], place.laminateId);
  const raw = new URLSearchParams(search).has("raw");
  const inModule = pathname.startsWith("/laminates/") && pathname.includes("/modules/");
  const inLayup = pathname.startsWith("/laminates/") && !inModule;

  const tabs: { labelKey: MessageKey; icon: LucideIcon; to: string | null; active: boolean }[] = [
    { labelKey: "tab.project", icon: FolderTree, to: "/", active: !inLayup && !inModule },
    { labelKey: "layers.title", icon: Layers, to: layup, active: inLayup },
    { labelKey: "module.clt.label", icon: Calculator, to: calculation, active: inModule && !raw },
    { labelKey: "raw.title", icon: FileSearch, to: calculation && `${calculation}?raw=1`, active: raw },
  ];
  return (
    <nav className="bottom-tabs" aria-label={t("tab.nav")}>
      {tabs.map(({ labelKey, icon: Icon, to, active }) =>
        to === null ? (
          <span key={labelKey} className="bottom-tab" aria-disabled="true">
            <Icon size={20} strokeWidth={1.75} aria-hidden="true" />
            <span className="bottom-tab-text">{t(labelKey)}</span>
          </span>
        ) : (
          <Link key={labelKey} to={to} className={active ? "bottom-tab active" : "bottom-tab"} aria-current={active ? "page" : undefined}>
            <Icon size={20} strokeWidth={1.75} aria-hidden="true" />
            <span className="bottom-tab-text">{t(labelKey)}</span>
          </Link>
        ),
      )}
    </nav>
  );
}
