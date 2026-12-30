import { FileSearch } from "lucide-react";
import type { RawData } from "../lib/generated/RawData";
import { lazyPage } from "../lib/lazyPage";
import { useT } from "../i18n";
import { useRawDataOpen } from "./rawDataOpen";
import { useFollowing } from "./useFollowing";
import "./RawDataPanel.css";

const RawDataSheet = lazyPage(() => import("./RawDataPanel").then((m) => m.RawDataSheet));

/** The raw data of a page of the project that is about several calculations:
 *  the same button in the same corner, and what `load` puts together behind
 *  it. `request` says when they are others; null: there are none. */
export function RawDataOf({ title, request, load }: { title: string; request: string | null; load: () => Promise<RawData> }) {
  const t = useT();
  const { isOpen, open, close } = useRawDataOpen();
  const asked = isOpen ? request : null;
  const { key, value, error } = useFollowing(asked, load);
  const current = key !== null && key === asked;
  return (
    <div className="raw-data-bar">
      <button type="button" className="raw-data-button" onClick={open}>
        <FileSearch size={16} aria-hidden="true" /> {t("raw.title")}
      </button>
      {isOpen && (
        <RawDataSheet
          title={title}
          data={current && error === null ? value : null}
          empty={
            current && error !== null ? (
              <p className="error">{t("rawData.failed", { message: error instanceof Error ? error.message : String(error) })}</p>
            ) : (
              <p className="hint">{t(request === null ? "raw.none" : "rawData.computing")}</p>
            )
          }
          onClose={close}
        />
      )}
    </div>
  );
}
