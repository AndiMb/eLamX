import { useState } from "react";
import { createPortal } from "react-dom";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { useNavigate } from "react-router-dom";
import {
  Columns3,
  ExternalLink,
  FilePlus,
  FileText,
  GraduationCap,
  Info,
  Languages,
  Maximize,
  Menu as MenuIcon,
  Minimize,
  Moon,
  Ruler,
  SaveAll,
  Search,
  Sun,
} from "lucide-react";
import { studentModeAtom, themeAtom } from "../store/settingsAtoms";
import { LOCALES, useLocale, useSetLocale, useT } from "../i18n";
import { MODULE_REGISTRY, modulePath } from "../lib/moduleRegistry";
import { runCommand } from "../lib/commands";
import { desktop } from "../lib/desktop";
import { toggleFullScreen, useFullScreen } from "../lib/fullScreen";
import { useIsNarrow } from "../lib/useIsMobile";
import { Menu, type MenuItem } from "./Menu";
import { NOTICES_ID, ProjectActions } from "./ProjectActions";
import { HistoryButtons } from "./HistoryButtons";
import { aboutOpenAtom } from "./aboutOpen";
import { updateStateAtom } from "../lib/offline/serviceWorker";
import { VERSION } from "../lib/version";

const JAVA_VERSION_URL = "https://github.com/AndiMb/eLamX2";

// Stylized layer stack as the logo mark - inline SVG, no asset. Staggered
// parallelograms (not equal full-width bars, which would read as a hamburger
// menu icon and falsely suggest a navigation drawer).
function LogoMark() {
  return (
    <span className="topbar-logo" aria-hidden="true">
      <svg width="20" height="20" viewBox="0 0 20 20" fill="none" aria-hidden="true">
        <path d="M6 3 L18 3 L14 7.2 L2 7.2 Z" fill="currentColor" opacity="0.9" />
        <path d="M6 8.4 L18 8.4 L14 12.6 L2 12.6 Z" fill="currentColor" opacity="0.6" />
        <path d="M6 13.8 L18 13.8 L14 18 L2 18 Z" fill="currentColor" opacity="0.35" />
      </svg>
    </span>
  );
}

/** Undo, open, save - and one menu with everything that is needed once a
 *  session or less. It was ten icons without a word on them. */
export function TopBar() {
  const t = useT();
  const locale = useLocale();
  const setLocale = useSetLocale();
  const [noLanguage, setNoLanguage] = useState<string | null>(null);
  const navigate = useNavigate();
  const narrow = useIsNarrow();
  const fullScreen = useFullScreen();
  const [studentMode, setStudentMode] = useAtom(studentModeAtom);
  const [theme, setTheme] = useAtom(themeAtom);
  const update = useAtomValue(updateStateAtom);
  const openAbout = useSetAtom(aboutOpenAtom);

  // "System" resolves to what the OS prefers, so the first press always flips.
  const dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);

  const notices = noLanguage ? document.getElementById(NOTICES_ID) : null;

  const items: MenuItem[] = [
    { id: "new", label: t("command.newProject"), icon: FilePlus, onSelect: () => void runCommand("file.new") },
    // A browser only ever downloads; asking where is the desktop shell's.
    ...(desktop() ? [{ id: "saveAs", label: t("command.saveAs"), icon: SaveAll, onSelect: () => void runCommand("file.saveAs") }] : []),
    { id: "report", label: t("command.report"), icon: FileText, onSelect: () => void runCommand("report.create") },
    { id: "compare", label: t("module.compare.label"), icon: Columns3, onSelect: () => navigate(modulePath(MODULE_REGISTRY.compare)) },
    // Not on a narrow screen, where there is no keyboard to save steps with.
    ...(narrow ? [] : [{ id: "search", label: t("menu.search"), hint: "Ctrl+K", icon: Search, onSelect: () => void runCommand("app.palette") }]),
    {
      id: "student",
      label: t(studentMode ? "menu.explanations.off" : "menu.explanations.on"),
      icon: GraduationCap,
      group: t("nav.settings"),
      onSelect: () => setStudentMode((v) => !v),
    },
    { id: "format", label: t("nav.formatSettings"), icon: Ruler, group: t("nav.settings"), onSelect: () => navigate("/settings/format") },
    {
      id: "theme",
      label: t(dark ? "topbar.theme.light" : "topbar.theme.dark"),
      icon: dark ? Sun : Moon,
      group: t("nav.settings"),
      onSelect: () => setTheme(dark ? "light" : "dark"),
    },
    ...(fullScreen === null
      ? []
      : [
          {
            id: "fullScreen",
            label: t(fullScreen ? "menu.fullScreen.exit" : "menu.fullScreen"),
            icon: fullScreen ? Minimize : Maximize,
            group: t("nav.settings"),
            onSelect: () => void toggleFullScreen(),
          },
        ]),
    // Each language names itself, for whoever cannot read the current one.
    ...LOCALES.filter((l) => l.id !== locale).map((l) => ({
      id: `language-${l.id}`,
      label: l.label,
      icon: Languages,
      group: t("nav.settings"),
      onSelect: () => {
        setNoLanguage(null);
        // It is fetched when it is first wanted, which needs a connection.
        Promise.resolve(setLocale(l.id)).catch(() => setNoLanguage(l.label));
      },
    })),
    {
      id: "java",
      label: t("menu.java"),
      hint: t("menu.java.hint"),
      icon: ExternalLink,
      group: "eLamX",
      onSelect: () => void window.open(JAVA_VERSION_URL, "_blank", "noopener"),
    },
    {
      id: "about",
      label: t("offline.about", { version: VERSION }),
      hint: t(update ? "offline.about.update" : "offline.about.hint"),
      icon: Info,
      group: "eLamX",
      onSelect: () => openAbout(true),
    },
  ];

  return (
    <header className="topbar">
      <span className="topbar-brand">
        <LogoMark />
        <span className="topbar-brand-text">eLamX</span>
      </span>
      <div className="topbar-actions">
        <HistoryButtons />
        <ProjectActions />
        <Menu label={t("menu.title")} trigger={<MenuIcon size={20} aria-hidden="true" />} items={items} className="icon-button topbar-menu" />
      </div>
      {noLanguage && notices && createPortal(
        <div className="project-notice" role="alert">
          <p>{t("topbar.language.failed", { name: noLanguage })}</p>
          <button type="button" onClick={() => setNoLanguage(null)}>
            {t("project.dismiss")}
          </button>
        </div>,
        notices,
      )}
    </header>
  );
}
