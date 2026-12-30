import { FileSearch } from "lucide-react";
import { MODULE_VIEWS } from "../modules";
import type { ModuleType } from "../lib/moduleRegistry";
import { useRawDataOpen } from "./rawDataOpen";
import { lazyPage } from "../lib/lazyPage";
import { useT } from "../i18n";
import "./RawDataPanel.css";

const RawDataPanel = lazyPage(() => import("./RawDataPanel").then((m) => m.RawDataPanel));

/** The way to the raw data on a page without a laminate's head: the same
 *  button at the same edge. Nothing where the module has no raw data. */
export function RawDataButton({ moduleId, ownerId }: { moduleId: ModuleType; ownerId: string }) {
  const t = useT();
  const rawData = useRawDataOpen();
  if (!MODULE_VIEWS[moduleId].raw) return null;
  return (
    <div className="raw-data-bar">
      <button type="button" className="raw-data-button" onClick={rawData.open}>
        <FileSearch size={16} aria-hidden="true" /> {t("raw.title")}
      </button>
      {rawData.isOpen && <RawDataPanel moduleId={moduleId} ownerId={ownerId} onClose={rawData.close} />}
    </div>
  );
}
