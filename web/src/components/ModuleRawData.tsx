import { useEffect, useRef, useState } from "react";
import type { RawData } from "../lib/generated/RawData";
import { ModuleCancelled, type ModuleHandle } from "../lib/modules/client";
import { useT } from "../i18n";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { useAnalysisName } from "./useAnalysisName";
import { RawDataSheet } from "./RawDataPanel";
import { useRawDataOpen } from "./rawDataOpen";
import { useFollowing } from "./useFollowing";

/** The raw data of a page whose core hands them out itself, asked for when they
 *  are opened. `request` says when they are others; null: there are none. */
export function ModuleRawData({
  kind,
  about,
  request,
  load,
  complete = (raw) => raw,
}: {
  kind: ModuleType;
  /** Which part of the analysis, where there are several. */
  about?: string | null;
  request: string | null;
  load: (onProgress: (done: number) => void) => ModuleHandle<RawData>;
  /** What the core was not told, for the reader. */
  complete?: (raw: RawData) => RawData;
}) {
  const t = useT();
  const { isOpen, close } = useRawDataOpen();
  const subject = useAnalysisName(kind);
  const label = t(MODULE_REGISTRY[kind].labelKey);
  const title = about ? `${label} ${about}` : label;
  const asked = isOpen ? request : null;
  const [done, setDone] = useState(0);
  const running = useRef<ModuleHandle<RawData> | null>(null);
  const { key, value, error } = useFollowing(asked, async () => {
    setDone(0);
    running.current = load(setDone);
    try {
      return complete(await running.current.promise);
    } finally {
      running.current = null;
    }
  });
  // Whoever closes the sheet no longer waits for it
  useEffect(() => {
    if (!isOpen) running.current?.cancel();
  }, [isOpen]);
  const ready = key !== null && key === asked && error === null ? value : null;

  if (!isOpen) return null;
  const percent = Math.floor(100 * done);
  const message = key === asked && error !== null && !(error instanceof ModuleCancelled) ? (error instanceof Error ? error.message : String(error)) : null;
  return (
    <RawDataSheet
      subject={subject}
      title={title}
      data={ready}
      empty={
        message ? (
          <p className="error">{t("rawData.failed", { message })}</p>
        ) : (
          <p className="hint">
            {request === null ? t("raw.none") : percent > 0 ? t("rawData.progress", { percent }) : t("rawData.computing")}
          </p>
        )
      }
      onClose={close}
    />
  );
}
