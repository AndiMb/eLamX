import { HashRouter, Routes, Route, useLocation } from "react-router-dom";
import { lazyPage } from "./lib/lazyPage";
import { useIsNarrow } from "./lib/useIsMobile";
import { useApplyTheme } from "./lib/useApplyTheme";
import { useApplyLocale } from "./i18n/useApplyLocale";
import { useResolvedMicromechanics } from "./store/useResolvedMicromechanics";
import { useGlobalShortcuts } from "./lib/commands";
import { useProjectHistory } from "./lib/history";
import { ProjectTree } from "./components/ProjectTree";
import { NOTICES_ID } from "./components/ProjectActions";
import { TopBar } from "./components/TopBar";
import { CommandPalette } from "./components/CommandPalette";
import { ReportLauncher } from "./components/ReportLauncher";
import { BottomTabs } from "./components/BottomTabs";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { IndexPage } from "./routes/IndexPage";
import { ModulePage, MaterialModulePage, ProjectModulePage } from "./routes/ModulePage";
import "./App.css";
import "./workbench.css";

// Their own chunks: a start opens on a calculation, and the bundle it waits
// for should hold that and no other page.
const LaminatePage = lazyPage(() => import("./routes/LaminatePage").then((m) => m.LaminatePage));
const MaterialPage = lazyPage(() => import("./routes/MaterialPage").then((m) => m.MaterialPage));
const MaterialCatalogPage = lazyPage(() => import("./routes/MaterialCatalogPage").then((m) => m.MaterialCatalogPage));
const FibrePage = lazyPage(() => import("./routes/ConstituentPage").then((m) => m.FibrePage));
const MatrixPage = lazyPage(() => import("./routes/ConstituentPage").then((m) => m.MatrixPage));
const FormatSettingsPage = lazyPage(() => import("./routes/FormatSettingsPage").then((m) => m.FormatSettingsPage));
const StudyPage = lazyPage(() => import("./routes/StudyPage").then((m) => m.default));

function AppRoutes() {
  return (
    <Routes>
      <Route index element={<IndexPage />} />
      <Route path="/laminates/:laminateId" element={<LaminatePage />} />
      <Route path="/laminates/:laminateId/modules/:moduleId" element={<ModulePage />} />
      <Route path="/modules/:moduleId" element={<ProjectModulePage />} />
      <Route path="/materials/database" element={<MaterialCatalogPage />} />
      <Route path="/materials/:materialId" element={<MaterialPage />} />
      <Route path="/materials/:materialId/modules/:moduleId" element={<MaterialModulePage />} />
      <Route path="/fibres/:fibreId" element={<FibrePage />} />
      <Route path="/matrices/:matrixId" element={<MatrixPage />} />
      <Route path="/settings/format" element={<FormatSettingsPage />} />
      <Route path="/studies/:studyId" element={<StudyPage />} />
    </Routes>
  );
}

// A page that throws takes only itself down: the sidebar and the top bar stay,
// and going to another page - a new key - starts the boundary afresh.
function Pages() {
  const location = useLocation();
  return (
    <ErrorBoundary key={location.pathname} scope="page">
      <AppRoutes />
    </ErrorBoundary>
  );
}

// Two shells, one threshold: the project tree beside the page, or - below it -
// the same tree as a page of its own and a bottom bar within the thumb's
// reach. Everything else adapts by stylesheet.
function Shell() {
  const narrow = useIsNarrow();
  useApplyTheme();
  useApplyLocale();
  useResolvedMicromechanics();
  useGlobalShortcuts();
  useProjectHistory();

  if (narrow) {
    return (
      <div className="app mobile">
        <TopBar />
        <div id={NOTICES_ID} />
        <div className="app-body">
          <main className="content mobile-content">
            <Pages />
          </main>
        </div>
        <BottomTabs />
        <ReportLauncher />
      </div>
    );
  }

  return (
    <div className="app">
      <TopBar />
      <div id={NOTICES_ID} />
      <CommandPalette />
      <ReportLauncher />
      <div className="app-body">
        <aside className="sidebar">
          <ProjectTree />
        </aside>
        <main className="content">
          <Pages />
        </main>
      </div>
    </div>
  );
}

// HashRouter (not BrowserRouter): this will eventually ship as a bundled
// desktop/mobile app (Tauri/Capacitor), where there is no server to configure
// a deep-link fallback for nested routes - hash-based routing needs none.
export default function App() {
  return (
    <ErrorBoundary scope="app">
      <HashRouter>
        <Shell />
      </HashRouter>
    </ErrorBoundary>
  );
}
