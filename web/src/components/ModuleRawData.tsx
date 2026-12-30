import { useMemo } from "react";
import type { RawData } from "../lib/generated/RawData";
import type { ModuleHandle } from "../lib/modules/client";
import { moduleRawData } from "../lib/modules/rawTables";
import { rawJson } from "../lib/rawData";
import { useLocale, useT } from "../i18n";
import { MODULE_REGISTRY, type ModuleType } from "../lib/moduleRegistry";
import { useAnalysisName } from "./useAnalysisName";
import { RawDataSheet, type RawDataContent } from "./RawDataPanel";
import { useRawDataOpen } from "./rawDataOpen";
import { useFollowing } from "./useFollowing";

/** The raw data of a page whose core hands them out itself, asked for when they
 *  are opened. `request` says when they are others; null: there are none. */
export function ModuleRawData({
  kind,
  about,
  request,
  load,
}: {
  kind: ModuleType;
  /** Which part of the analysis, where there are several. */
  about?: string | null;
  request: string | null;
  load: () => ModuleHandle<RawData>;
}) {
  const t = useT();
  const locale = useLocale();
  const { isOpen, close } = useRawDataOpen();
  const subject = useAnalysisName(kind);
  const label = t(MODULE_REGISTRY[kind].labelKey);
  const title = about ? `${label} ${about}` : label;
  const asked = isOpen ? request : null;
  const { key, value, error } = useFollowing(asked, () => load().promise);
  const ready = key !== null && key === asked && error === null ? value : null;

  const data = useMemo(
    (): RawDataContent | null =>
      ready && {
        raw: moduleRawData(ready, t, locale),
        json: () => {
          const { input, ...response } = ready;
          return rawJson({
            calculation: subject === title ? title : `${subject} – ${title}`,
            version: import.meta.env.VITE_ELAMX_VERSION,
            build: import.meta.env.VITE_ELAMX_BUILD,
            request: input,
            response,
          });
        },
      },
    [ready, t, locale, subject, title],
  );

  if (!isOpen) return null;
  const message = key === asked && error !== null ? (error instanceof Error ? error.message : String(error)) : null;
  return (
    <RawDataSheet
      subject={subject}
      title={title}
      data={data}
      empty={request === null ? undefined : message ? t("rawData.failed", { message }) : t("rawData.preparing")}
      onClose={close}
    />
  );
}
