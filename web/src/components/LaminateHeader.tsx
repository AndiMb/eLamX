import { useEffect, useRef } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { NavLink } from "react-router-dom";
import { FileSearch, Layers, Plus } from "lucide-react";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { activeAnalysisIndex } from "../store/analysisAtoms";
import { laminateCalculationsFamily, placeAtom, type CalculationEntry } from "../store/workspaceAtoms";
import { expandedStack, shortStackNotation } from "../lib/angleStack";
import { MODULE_REGISTRY, modulePath, type ModuleType } from "../lib/moduleRegistry";
import { isAvailable } from "../modules";
import { Menu } from "./Menu";
import { useCalculationMenu } from "./useCalculationMenu";
import { useRawDataOpen } from "./rawDataOpen";
import { lazyPage } from "../lib/lazyPage";
import { StackViz } from "./StackViz";
import { QuantityDisplay } from "./QuantityDisplay";
import { ResultBar } from "./ResultBar";
import { useIsNarrow } from "../lib/useIsMobile";
import { useT } from "../i18n";

const RawDataPanel = lazyPage(() => import("./RawDataPanel").then((m) => m.RawDataPanel));

/**
 * The head of every page about a laminate: which one, what it says right now,
 * and the way to the raw data - the same three things in the same place on
 * all of them.
 *
 * On a narrow screen, where there is no tree, a row of tabs holds what the
 * tree would show under the laminate, and the result stands at the lower edge
 * above the bottom bar.
 */
export function LaminateHeader({ laminateId, moduleId }: { laminateId: string; moduleId: ModuleType | null }) {
  const t = useT();
  const narrow = useIsNarrow();
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const setPlace = useSetAtom(placeAtom);
  const rawData = useRawDataOpen();

  // The page's calculation, or the last one: the layup has none of its own,
  // and looking at it should not lose the place.
  useEffect(() => {
    if (moduleId) setPlace({ laminateId, moduleId });
  }, [laminateId, moduleId, setPlace]);

  const notation = shortStackNotation(
    config.layers.map((l) => l.angle),
    config.symmetric,
    config.withMiddleLayer,
  );
  const { plies, thickness } = expandedStack(
    config.layers.map((l) => l.thickness),
    config.symmetric,
    config.withMiddleLayer,
  );
  const identity = (
    <>
      <StackViz layers={config.layers} symmetric={config.symmetric} withMiddleLayer={config.withMiddleLayer} variant="strip" />
      <span className="laminate-title">
        <span className="context-name">{config.name}</span>
        <span className="context-notation" title={notation}>
          {notation}
        </span>
      </span>
    </>
  );

  return (
    <>
      <header className="laminate-header">
        {moduleId ? (
          <NavLink to={`/laminates/${laminateId}`} className="laminate-identity" title={t("context.openLayup")}>
            {identity}
          </NavLink>
        ) : (
          <div className="laminate-identity">{identity}</div>
        )}
        <span className="context-facts">
          {t(plies === 1 ? "context.plies.one" : "context.plies", { count: plies })} ·{" "}
          <QuantityDisplay category="thickness" value={thickness} />
        </span>
        {!narrow && (
          <>
            <ResultBar laminateId={laminateId} moduleId={moduleId} />
            <button type="button" className="raw-data-button" onClick={rawData.open}>
              <FileSearch size={16} aria-hidden="true" /> {t("raw.title")}
            </button>
          </>
        )}
      </header>
      {narrow && <CalculationTabs laminateId={laminateId} moduleId={moduleId} />}
      {narrow && <ResultBar laminateId={laminateId} moduleId={moduleId} docked />}
      {rawData.isOpen && <RawDataPanel moduleId={moduleId ?? "clt"} ownerId={laminateId} onClose={rawData.close} />}
    </>
  );
}

function CalculationTabs({ laminateId, moduleId }: { laminateId: string; moduleId: ModuleType | null }) {
  const t = useT();
  const calculations = useAtomValue(laminateCalculationsFamily(laminateId)).filter((entry) => isAvailable(entry.kind));
  const active = useAtomValue(activeAnalysisIndex(moduleId ?? "clt", laminateId));
  const menu = useCalculationMenu(laminateId);
  // A view opened without being attached still needs its tab while it is on.
  const shown: CalculationEntry[] = [{ kind: "clt", index: 0, name: "" }, ...calculations];
  if (moduleId && !shown.some((entry) => entry.kind === moduleId)) shown.push({ kind: moduleId, index: 0, name: "" });

  // The open one may be past the edge of the row.
  const row = useRef<HTMLElement>(null);
  useEffect(() => {
    row.current?.querySelector(".active")?.scrollIntoView({ block: "nearest", inline: "center" });
  }, [moduleId, active]);

  return (
    <nav ref={row} className="calculation-tabs" aria-label={t("calculation.tabs")}>
      <NavLink to={`/laminates/${laminateId}`} end className="calculation-tab">
        <Layers size={16} aria-hidden="true" /> {t("layers.title")}
      </NavLink>
      {shown.map(({ kind, index, name }) => {
        const mod = MODULE_REGISTRY[kind];
        const Icon = mod.icon;
        return (
          <NavLink
            key={`${kind}-${index}`}
            to={calculations.filter((c) => c.kind === kind).length > 1 ? modulePath(mod, laminateId, index) : modulePath(mod, laminateId)}
            aria-current={kind === moduleId && index === active ? "page" : "false"}
            className={({ isActive }) => `calculation-tab${isActive && index === active ? " active" : ""}`}
          >
            <Icon size={16} aria-hidden="true" /> {name || t(mod.labelKey)}
          </NavLink>
        );
      })}
      <Menu
        className="calculation-tab add"
        label={t("calculation.add")}
        trigger={<Plus size={18} aria-hidden="true" />}
        items={menu}
      />
    </nav>
  );
}
