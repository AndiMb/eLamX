import { useEffect, useRef, useState, type ReactNode } from "react";
import { useAtomValue } from "jotai";
import { X } from "lucide-react";
import { desktop } from "../lib/desktop";
import { installPromptAtom } from "../lib/offline/install";
import { acceptUpdate, offlineStateAtom, updateStateAtom } from "../lib/offline/serviceWorker";
import { askForPersistence, deletesAfterAWeek, isWebKit, persistedAtom } from "../lib/offline/storage";
import { BUILD, VERSION } from "../lib/version";
import { useT } from "../i18n";

const SOURCE_URL = "https://github.com/AndiMb/eLamX";

/** Which version this is, whether it works without a network, where the
 *  project lives and under what licence all of it stands. */
export function AboutDialog({ onClose }: { onClose: () => void }) {
  const t = useT();
  const dialog = useRef<HTMLDialogElement>(null);
  const offline = useAtomValue(offlineStateAtom);
  const update = useAtomValue(updateStateAtom);
  const persisted = useAtomValue(persistedAtom);
  const install = useAtomValue(installPromptAtom);
  const [asked, setAsked] = useState(false);
  const shell = desktop() !== null;

  useEffect(() => {
    const element = dialog.current;
    if (element && !element.open) element.showModal();
    return () => element?.close();
  }, []);

  return (
    <dialog ref={dialog} className="about-dialog" aria-labelledby="about-title" onClose={onClose}>
      <header>
        <h2 id="about-title">
          eLamX {VERSION} <span className="about-build">({BUILD})</span>
        </h2>
        <button type="button" className="icon-button" onClick={onClose} aria-label={t("offline.close")} title={t("offline.close")}>
          <X size={18} />
        </button>
      </header>

      {update && (
        <Row title={t("offline.updateTitle")}>
          <p>{t(update === "waiting" ? "offline.update" : "offline.updateElsewhere")}</p>
          <button type="button" className="btn-primary" onClick={acceptUpdate}>
            {t("offline.updateNow")}
          </button>
        </Row>
      )}

      <Row title={t("offline.title")}>
        <p>{t(shell ? "offline.state.desktop" : `offline.state.${offline}`)}</p>
        {install && (
          <button type="button" onClick={() => void install.prompt()}>
            {t("offline.install")}
          </button>
        )}
      </Row>

      <Row title={t("offline.storage")}>
        <p>{t(shell ? "offline.storage.desktop" : persisted ? "offline.storage.persisted" : "offline.storage.bestEffort")}</p>
        {deletesAfterAWeek() && !persisted && <p>{t("offline.storage.week")}</p>}
        {!shell && !persisted && !isWebKit() && persisted !== null && (
          <>
            <button type="button" onClick={() => void askForPersistence().finally(() => setAsked(true))}>
              {t("offline.storage.ask")}
            </button>
            {asked && <p role="status">{t("offline.storage.refused")}</p>}
          </>
        )}
      </Row>

      <Row title={t("offline.privacy")}>
        <p>{t("offline.privacy.text")}</p>
      </Row>

      <Row title={t("offline.licence")}>
        <p>
          {t("offline.licence.text")}{" "}
          <a href={SOURCE_URL} target="_blank" rel="noopener noreferrer">
            {SOURCE_URL.replace("https://", "")}
          </a>
        </p>
        <TextFile title={t("offline.licence.own")} file="LICENSE.txt" />
        <TextFile title={t("offline.licence.others")} file="THIRD-PARTY-LICENSES.txt" />
      </Row>
    </dialog>
  );
}

function Row({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h3>{title}</h3>
      {children}
    </section>
  );
}

/** Shown here and not opened as a page, which an installed app and the desktop
 *  shell would have no way back from. */
function TextFile({ title, file }: { title: string; file: string }) {
  const t = useT();
  const [text, setText] = useState<string | null>(null);
  const load = async () => {
    try {
      const response = await fetch(new URL(file, document.baseURI));
      if (!response.ok) throw new Error(String(response.status));
      setText(await response.text());
    } catch {
      setText(t("offline.licence.missing"));
    }
  };
  return (
    <details onToggle={(event) => event.currentTarget.open && text === null && void load()}>
      <summary>{title}</summary>
      <pre tabIndex={0}>{text ?? "…"}</pre>
    </details>
  );
}
