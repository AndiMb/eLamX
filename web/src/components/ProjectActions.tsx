import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { useAtom, useAtomValue, useSetAtom, useStore } from "jotai";
import { createPortal } from "react-dom";
import { useNavigate } from "react-router-dom";
import { startedAtom } from "../store/workspaceAtoms";
import { FolderOpen, Save, Undo2 } from "lucide-react";
import { downloadProject, exportProject, importProject, isNewerFile, needsNewerElamx } from "../lib/projectFile";
import type { ProjectFormat } from "../lib/projectFile";
import { decodeXml, EncodingError } from "../lib/decodeXml";
import { desktop, type DesktopProject } from "../lib/desktop";
import { registerCommand } from "../lib/commands";
import { historyAtom, historyStep, undoProject } from "../lib/history";
import { isQuotaError } from "../lib/offline/storage";
import type { ImportNotice } from "../lib/webExtension";
import { forcesText } from "../lib/strengthText";
import { criterionName } from "../lib/types";
import {
  foreignProjectAtom,
  importNoticesAtom,
  loadProjectAtom,
  newProjectAtom,
  projectFilePathAtom,
  projectNameAtom,
  projectSnapshotAtom,
} from "../store/projectAtoms";
import { hasInvalidInputAtom } from "../store/inputAtoms";
import { settleMicromechanicsAtom } from "../store/micromechanicsAtoms";
import { useLocale, useT, type Locale } from "../i18n";

/** Where the notices stand: in the page, between the bar and the work, so that
 *  they push it down instead of covering a result. */
export const NOTICES_ID = "project-notices";
const notice = (content: ReactNode) => {
  const place = document.getElementById(NOTICES_ID);
  return place && createPortal(content, place);
};

// Opening and saving `.elamx` files, in the top bar's reserved file slot.
//
// `.elamxb` opens too, and only opens: it is the batch mode's INPUT shorthand,
// the original has no writer for it either, and a project saved from here is a
// project rather than the question that produced it.

/** Which reader a file needs, by its name. The extension is the whole signal -
 *  both formats are `<elamx>` documents, and the original's batch mode asks for
 *  the reduced one with a switch rather than by looking. */
function formatOf(name: string): ProjectFormat {
  return /\.elamxb$/i.test(name) ? "reduced" : "project";
}

/** One notice as a sentence. */
function noticeText(notice: ImportNotice, t: ReturnType<typeof useT>, locale: Locale): string {
  switch (notice.kind) {
    case "unknown_web_extension_schema":
      return t("project.notice.unknownWebExtensionSchema", { schema: notice.schema });
    case "invalid_web_extension":
      return t("project.notice.invalidWebExtension", { message: notice.message });
    case "comparison_variant_dropped":
      return t("project.notice.comparisonVariantDropped", {
        laminate: notice.laminate,
        loadCase: notice.loadCase,
      });
    case "study_load_case_dropped":
      return t("project.notice.studyLoadCaseDropped", { study: notice.study, loadCase: notice.loadCase });
    case "stale_layer_criteria": {
      const criteria = notice.extra.map((id) => criterionName(id, t)).join(", ");
      return notice.reason === "criterion_changed" && notice.layer !== null
        ? t("project.notice.staleLayerCriteria.changed", {
            laminate: notice.laminate,
            layer: notice.layer,
            criteria,
          })
        : t("project.notice.staleLayerCriteria.missing", { laminate: notice.laminate, criteria });
    }
    case "stale_optimization_shear":
      return t("project.notice.staleOptimizationShear", {
        optimization: notice.optimization,
        forces: forcesText(notice, locale),
      });
    case "unknown_layer_criterion":
      return t("project.notice.unknownLayerCriterion", {
        laminate: notice.laminate,
        layer: notice.layer,
        criterion: notice.criterion,
      });
    case "kept_element":
      return t("project.notice.keptElement", { element: notice.element, parent: notice.parent });
    case "ignored_element":
      return t("project.notice.ignoredElement", { element: notice.element, parent: notice.parent });
    case "unknown_material_class":
      return t("project.notice.unknownMaterialClass", {
        material: notice.material,
        class: notice.class,
      });
    case "missing_parameters":
      return t("project.notice.missingParameters", {
        materials: notice.materials.join(", "),
        criteria: notice.criteria.map((id) => criterionName(id, t)).join(", "),
      });
    case "duplicate_laminate_id":
      return t("project.notice.duplicateLaminateId", { laminate: notice.laminate });
    case "unreadable_sandwich":
      return t("project.notice.unreadableSandwich", { name: notice.name, field: notice.field });
  }
}
//
// Two paths, one set of buttons. In a browser it is a hidden <input
// type="file"> driven by a real button, rather than the File System Access
// API: showOpenFilePicker() exists only in Chromium, and this has to work on
// the phone and in Firefox and Safari too. The cost is that "Save" downloads a
// fresh copy instead of writing back to the file that was opened - which the
// browser does not permit portably anyway.
//
// In the desktop shell that cost disappears: the system dialog hands over a
// path, and Save writes to it. The path is the only new piece of state, and it
// is what tells the two apart - `desktop()` is null in a tab, and everything
// below falls back to the download.
export function ProjectActions() {
  const t = useT();
  const locale = useLocale();
  const fileInput = useRef<HTMLInputElement>(null);
  // The effect below re-runs whenever its callbacks change; announcing more
  // than once is harmless but pointless, and the main process would have to
  // keep guarding against a second delivery.
  const announced = useRef(false);
  const loadProject = useSetAtom(loadProjectAtom);
  const newProject = useSetAtom(newProjectAtom);
  const setStarted = useSetAtom(startedAtom);
  const store = useStore();
  const navigate = useNavigate();
  const [projectName, setProjectName] = useAtom(projectNameAtom);
  const [filePath, setFilePath] = useAtom(projectFilePathAtom);
  const [error, setError] = useState<string | null>(null);
  const [notices, setNotices] = useAtom(importNoticesAtom);
  const [foreign, setForeign] = useAtom(foreignProjectAtom);
  // What was just opened, for as long as that is the last step taken: the work
  // it replaced is one press away.
  const history = useAtomValue(historyAtom);
  const [openedAt, setOpenedAt] = useState<{ text: string; depth: number } | null>(null);
  const setOpened = useCallback((text: string) => setOpenedAt({ text, depth: store.get(historyAtom)?.past.length ?? 0 }), [store]);
  useEffect(() => {
    if (!openedAt) return;
    const timer = setTimeout(() => setOpenedAt(null), 12_000);
    return () => clearTimeout(timer);
  }, [openedAt]);
  const opened = openedAt && history && openedAt.depth > 0 && history.past.length === openedAt.depth ? openedAt.text : null;
  // Said at the first save that makes the file one older versions do not open.
  const toldNewer = useRef(false);
  const [savedNewer, setSavedNewer] = useState(false);
  const [busy, setBusy] = useState(false);
  // Saved while a field held a text it could not use.
  const [savedBefore, setSavedBefore] = useState(false);
  const shell = desktop();

  const report = (e: unknown) => {
    // The core names the offending element, which is far more useful than a
    // generic "invalid file" - so show its message rather than replacing it.
    setError(e instanceof Error ? e.message : String(e));
  };

  const load = useCallback(
    async (project: DesktopProject | { xml: string; name: string; filePath?: string }, file = project.filePath ?? "") => {
      setBusy(true);
      setError(null);
      try {
        const read = await importProject(project.xml, formatOf(file));
        historyStep(t("history.label.opened"), () => loadProject(read));
        toldNewer.current = false;
        setSavedNewer(false);
        setOpened(t("project.opened", { name: project.name }));
        setProjectName(project.name);
        setFilePath(project.filePath ?? null);
        // The page may be about a laminate of the project just closed.
        setStarted(true);
        navigate("/");
      } catch (e) {
        setError(
          isQuotaError(e)
            ? t("project.tooLarge", { name: project.name })
            : isNewerFile(e)
              ? t("coreError.plain", { message: e instanceof Error ? e.message : String(e) })
              : t("project.broken", { name: project.name, message: e instanceof Error ? e.message : String(e) }),
        );
      } finally {
        setBusy(false);
      }
    },
    [loadProject, setOpened, setProjectName, setFilePath, setStarted, navigate, t],
  );

  const openFromBrowser = async (file: File) => {
    const name = file.name.replace(/\.elamxb?$/i, "");
    let xml: string;
    try {
      xml = decodeXml(new Uint8Array(await file.arrayBuffer()));
    } catch (e) {
      setError(
        e instanceof EncodingError
          ? t("project.encoding", { name, encoding: e.encoding })
          : t("project.broken", { name, message: e instanceof Error ? e.message : String(e) }),
      );
      return;
    }
    await load({ xml, name }, file.name);
  };

  const open = useCallback(async () => {
    if (!shell) {
      fileInput.current?.click();
      return;
    }
    try {
      const project = await shell.openProject(filePath);
      if (project) await load(project);
    } catch (e) {
      report(e);
    }
  }, [shell, filePath, load]);

  const save = useCallback(
    async (askWhere: boolean) => {
      setBusy(true);
      setError(null);
      const unfinished = store.get(hasInvalidInputAtom);
      setSavedBefore(false);
      try {
        await store.set(settleMicromechanicsAtom);
        const snapshot = store.get(projectSnapshotAtom);
        const xml = await exportProject(snapshot);
        const tell = () => {
          if (toldNewer.current || snapshot.version === "2" || !needsNewerElamx(xml)) return;
          toldNewer.current = true;
          setSavedNewer(true);
        };
        if (!shell) {
          downloadProject(xml, projectName || "eLamX");
          setSavedBefore(unfinished);
          tell();
          return;
        }
        const saved = await shell.saveProject(
          xml,
          askWhere ? null : filePath,
          projectName || "eLamX",
        );
        if (saved) {
          setFilePath(saved.filePath);
          setProjectName(saved.name);
          setSavedBefore(unfinished);
          tell();
        }
      } catch (e) {
        report(e);
      } finally {
        setBusy(false);
      }
    },
    [shell, projectName, filePath, setFilePath, setProjectName, store],
  );

  const startNew = useCallback(() => {
    setError(null);
    toldNewer.current = false;
    setSavedNewer(false);
    historyStep(t("command.newProject"), () => newProject());
    setOpened(t("project.started"));
    setStarted(true);
    navigate("/");
  }, [newProject, setOpened, setStarted, navigate, t]);

  // The file actions as commands, so a shortcut, the native menu and the
  // buttons all run the same code. In the shell the menu has the accelerators
  // for these keys and sends the command itself; see `nativeInDesktop`.
  useEffect(() => {
    const unregister = [
      registerCommand({
        id: "file.new",
        label: "command.newProject",
        // No key: Ctrl+N opens a browser window, and a page cannot have it.
        // The desktop menu gives it one.
        when: () => !busy,
        run: startNew,
      }),
      registerCommand({
        id: "file.open",
        label: "topbar.open",
        shortcut: "Mod+O",
        nativeInDesktop: true,
        when: () => !busy,
        run: open,
      }),
      registerCommand({
        id: "file.save",
        label: "topbar.save",
        shortcut: "Mod+S",
        nativeInDesktop: true,
        when: () => !busy,
        run: () => save(false),
      }),
      registerCommand({
        id: "file.saveAs",
        label: "command.saveAs",
        shortcut: "Mod+Shift+S",
        nativeInDesktop: true,
        when: () => !busy,
        run: () => save(true),
      }),
    ];
    return () => unregister.forEach((stop) => stop());
  }, [open, save, startNew, busy]);

  // The menu's commands are routed by useGlobalShortcuts, with the rest of
  // the keys; what stays here is the file the shell hands over.
  useEffect(() => {
    if (!shell) return;
    const stopOpened = shell.onProjectOpened((project) => void load(project));
    // Only now can a double-clicked file be delivered - before this there was
    // nobody to deliver it to.
    if (!announced.current) {
      announced.current = true;
      shell.ready();
    }
    return stopOpened;
  }, [shell, load]);

  // One language setting, not two: the menu is built in the main process,
  // which has none of the app's catalogs.
  useEffect(() => {
    shell?.setLocale(locale);
  }, [shell, locale]);

  return (
    <>
      <div className="topbar-file-slot">
        <input
          ref={fileInput}
          type="file"
          aria-label={t("topbar.open")}
          accept=".elamx,.elamxb,application/xml,text/xml"
          hidden
          onChange={(e) => {
            const file = e.target.files?.[0];
            // Reset first, so picking the same file twice fires again.
            e.target.value = "";
            if (file) void openFromBrowser(file);
          }}
        />
        <button
          type="button"
          className="topbar-file"
          onClick={() => void open()}
          disabled={busy}
          title={t("topbar.open.hint")}
          aria-label={t("topbar.open")}
        >
          <FolderOpen size={18} strokeWidth={1.75} aria-hidden="true" />
          <span>{t("topbar.open")}</span>
        </button>
        <button
          type="button"
          className="topbar-file"
          onClick={() => void save(false)}
          disabled={busy}
          title={filePath ? t("topbar.save.toFile", { file: filePath }) : t("topbar.save.hint")}
          aria-label={t("topbar.save")}
        >
          <Save size={18} strokeWidth={1.75} aria-hidden="true" />
          <span>{t("topbar.save")}</span>
        </button>
      </div>
      {(notices.length > 0 || opened || foreign || savedNewer || savedBefore) && !error && notice(
        // What was read but could not be used, or who opened it. Not an error -
        // the project is open - but nothing to find out about by its absence.
        <div className="project-notice" role="status">
          <div>
            {opened && (
              <p>
                {opened}{" "}
                <button type="button" onClick={() => undoProject()}>
                  <Undo2 size={16} aria-hidden="true" /> {t("command.undo")}
                </button>
              </p>
            )}
            {savedBefore && <p>{t("input.saved")}</p>}
            {savedNewer && <p>{t("project.savedNewer")}</p>}
            {foreign && <p>{t("project.foreign", { name: projectName })}</p>}
            {notices.length === 1 && <p>{noticeText(notices[0], t, locale)}</p>}
            {notices.length > 1 && (
              <details>
                <summary>{t("project.notices.title", { count: notices.length })}</summary>
                <ul>
                  {notices.map((item, i) => (
                    <li key={i}>{noticeText(item, t, locale)}</li>
                  ))}
                </ul>
              </details>
            )}
          </div>
          <button type="button" onClick={() => (setNotices([]), setOpenedAt(null), setForeign(false), setSavedNewer(false), setSavedBefore(false))}>
            {t("project.dismiss")}
          </button>
        </div>,
      )}
      {error && (
        <div className="project-error" role="alert">
          <strong>{t("project.readError.title")}</strong>
          <span>{error}</span>
          <button type="button" onClick={() => setError(null)}>
            {t("project.dismiss")}
          </button>
        </div>
      )}
    </>
  );
}
