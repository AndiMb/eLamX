import { lazy, Suspense } from "react";
import { atom, useAtom, useAtomValue, useSetAtom } from "jotai";
import { acceptUpdate, updateStateAtom } from "../lib/offline/serviceWorker";
import {
  changesAtom,
  CHANGES_THAT_MATTER,
  deletesAfterAWeek,
  persistedAtom,
  storageFullAtom,
  warningSeenAtom,
} from "../lib/offline/storage";
import { runCommand } from "../lib/commands";
import { useT } from "../i18n";
import { aboutOpenAtom } from "./aboutOpen";
import "./offline.css";

const AboutDialog = lazy(() => import("./AboutDialog").then((m) => ({ default: m.AboutDialog })));

const updatePutOffAtom = atom(false);

/**
 * What the reader has to be told about the program itself - at most one thing
 * at a time, the most urgent first - and the window with the rest.
 */
export function OfflineNotices() {
  const [aboutOpen, setAboutOpen] = useAtom(aboutOpenAtom);
  return (
    <>
      <Notice />
      {aboutOpen && (
        <Suspense fallback={null}>
          <AboutDialog onClose={() => setAboutOpen(false)} />
        </Suspense>
      )}
    </>
  );
}

function Notice() {
  const t = useT();
  const update = useAtomValue(updateStateAtom);
  const [putOff, setPutOff] = useAtom(updatePutOffAtom);
  const [full, setFull] = useAtom(storageFullAtom);
  const persisted = useAtomValue(persistedAtom);
  const changes = useAtomValue(changesAtom);
  const [warned, setWarned] = useAtom(warningSeenAtom);
  const openAbout = useSetAtom(aboutOpenAtom);
  const save = () => void runCommand("file.save");

  if (full) {
    return (
      <div className="app-notice danger" role="alert">
        <p>{t("offline.full")}</p>
        <div>
          <button type="button" className="btn-primary" onClick={save}>
            {t("offline.save")}
          </button>
          <button type="button" onClick={() => setFull(false)}>
            {t("offline.close")}
          </button>
        </div>
      </div>
    );
  }
  if (update && !putOff) {
    return (
      <div className="app-notice" role="status">
        <p>{t(update === "waiting" ? "offline.update" : "offline.updateElsewhere")}</p>
        <div>
          <button type="button" className="btn-primary" onClick={acceptUpdate}>
            {t("offline.updateNow")}
          </button>
          <button type="button" onClick={() => setPutOff(true)}>
            {t("offline.later")}
          </button>
        </div>
      </div>
    );
  }
  if (!warned && !persisted && changes >= CHANGES_THAT_MATTER && deletesAfterAWeek()) {
    return (
      <div className="app-notice" role="status">
        <p>{t("offline.weekWarning")}</p>
        <div>
          <button
            type="button"
            className="btn-primary"
            onClick={() => {
              setWarned(true);
              save();
            }}
          >
            {t("offline.save")}
          </button>
          <button type="button" onClick={() => openAbout(true)}>
            {t("offline.more")}
          </button>
          <button type="button" onClick={() => setWarned(true)}>
            {t("offline.close")}
          </button>
        </div>
      </div>
    );
  }
  return null;
}
