import { useAtom } from "jotai";
import { X } from "lucide-react";
import { startedAtom } from "../store/workspaceAtoms";
import { runCommand } from "../lib/commands";
import { useT } from "../i18n";

/** One line on a first start: this is an example, change it - and the way in
 *  for someone who brings a file from eLamX. */
export function StartBanner() {
  const t = useT();
  const [started, setStarted] = useAtom(startedAtom);
  if (started) return null;
  return (
    <div className="start-banner">
      <p>{t("start.example")}</p>
      <button type="button" onClick={() => runCommand("file.open")}>
        {t("start.open")}
      </button>
      <button
        type="button"
        className="icon-button"
        onClick={() => setStarted(true)}
        aria-label={t("start.dismiss")}
        title={t("start.dismiss")}
      >
        <X size={18} />
      </button>
    </div>
  );
}
