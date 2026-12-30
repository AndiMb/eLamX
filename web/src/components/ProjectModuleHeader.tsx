import type { ReactNode } from "react";
import { FileSearch } from "lucide-react";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { useIsNarrow } from "../lib/useIsMobile";
import { useT } from "../i18n";
import { useAnalysisName } from "./useAnalysisName";
import { useRawDataOpen } from "./rawDataOpen";
import "./ProjectModuleHeader.css";

/**
 * The head of a page about the project: which analysis, what it says right now,
 * and the way to the raw data - where LaminateHeader has them on the pages of a
 * laminate. The raw data has its button on a narrow screen as well: the bottom
 * bar's leads to the laminate's.
 */
export function ProjectModuleHeader({ kind, summary }: { kind: ModuleType; summary: ReactNode }) {
  const t = useT();
  const narrow = useIsNarrow();
  const rawData = useRawDataOpen();
  const { icon: Icon, labelKey } = MODULE_REGISTRY[kind];
  const name = useAnalysisName(kind);
  const label = t(labelKey);
  return (
    <>
      <header className="laminate-header project-module-header">
        <div className="laminate-identity">
          <Icon size={20} strokeWidth={1.75} aria-hidden="true" />
          <h1 className="laminate-title">
            <span className="context-name">{name}</span>
            {name !== label && <span className="context-notation">{label}</span>}
          </h1>
        </div>
        {!narrow && summary && <div className="result-bar">{summary}</div>}
        <button type="button" className="raw-data-button" onClick={rawData.open}>
          <FileSearch size={16} aria-hidden="true" /> {t("raw.title")}
        </button>
      </header>
      {narrow && summary && <div className="result-bar docked">{summary}</div>}
    </>
  );
}
