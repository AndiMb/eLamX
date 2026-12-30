import { useEffect } from "react";
import { atom, useAtom, useAtomValue } from "jotai";
import { useLocation } from "react-router-dom";
import { X } from "lucide-react";
import { startedAtom } from "../store/workspaceAtoms";
import { historyAtom } from "../lib/history";
import { runCommand } from "../lib/commands";
import { useT } from "../i18n";

/** The page this visit began on; the line stands there and nowhere else. */
const firstPageAtom = atom<string | null>(null);

/** One line on a first start: this is an example, change it - and the way in
 *  for someone who brings a file from eLamX. It has done its work with the
 *  first change, and costs a phone a row on every page until then. */
export function StartBanner() {
  const t = useT();
  const { pathname } = useLocation();
  const [started, setStarted] = useAtom(startedAtom);
  const [firstPage, setFirstPage] = useAtom(firstPageAtom);
  const changed = (useAtomValue(historyAtom)?.past.length ?? 0) > 0;

  useEffect(() => setFirstPage((page) => page ?? pathname), [pathname, setFirstPage]);
  useEffect(() => {
    if (changed) setStarted(true);
  }, [changed, setStarted]);

  if (started || changed || (firstPage !== null && firstPage !== pathname)) return null;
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
