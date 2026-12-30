import { useRef, useState } from "react";
import { useAtom, useAtomValue, useSetAtom, useStore } from "jotai";
import { NavLink, useLocation, useNavigate } from "react-router-dom";
import {
  Calculator,
  ChartSpline,
  Columns3,
  Copy,
  Diamond,
  Droplet,
  Grid3x3,
  Layers,
  Library,
  MoreVertical,
  Pencil,
  Plus,
  Spline,
  Trash2,
  type LucideIcon,
} from "lucide-react";
import {
  activeLoadCaseFamily,
  addLaminateAtom,
  addLoadCaseAtom,
  duplicateLaminateAtom,
  laminateConfigFamily,
  laminateIdsAtom,
  loadCasesOf,
  removeLoadCaseAtom,
  selectedLoadCaseFamily,
  usedMaterialIdsAtom,
} from "../store/laminateAtoms";
import { addColumnAtom } from "../store/comparisonColumns";
import { deleteLaminateAtom } from "../store/projectAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { dependentMaterialsAtom, fibresAtom, matricesAtom } from "../store/micromechanicsAtoms";
import { addStudyAtom, studiesAtom } from "../store/studyAtoms";
import { activeAnalysisIndex, addAnalysisAtom, analysesOf, isAnalysisKind } from "../store/analysisAtoms";
import { hiddenCalculationsFamily, laminateCalculationsFamily, type CalculationEntry } from "../store/workspaceAtoms";
import { historyStep } from "../lib/history";
import { defaultFibre, defaultMaterial, defaultMatrix } from "../lib/constants";
import { shortStackNotation } from "../lib/angleStack";
import { MODULE_REGISTRY, modulePath, type ModuleDefinition } from "../lib/moduleRegistry";
import { availableModules, isAvailable } from "../modules";
import { Menu, type MenuItem } from "./Menu";
import { useCalculationActions } from "./useCalculationActions";
import { useCalculationMenu } from "./useCalculationMenu";
import { useT } from "../i18n";

// The project as eLamX shows it ("eLamX Übersicht"): materials, laminates with
// their calculations under them, optimisations - and under a laminate only
// what it has. One component for the desktop's tree and for the overview page
// of the touch shell, so both name and order things alike.

/** One entry: a link, renamed in place, with its actions behind one button. */
function TreeRow({
  to,
  icon: Icon,
  name,
  detail,
  onRename,
  actions,
  current,
}: {
  to: string;
  icon: LucideIcon;
  name: string;
  detail?: string;
  onRename?: (name: string) => void;
  actions: MenuItem[];
  /** Overrides the link's own idea of being the open one. */
  current?: boolean;
}) {
  const t = useT();
  const row = useRef<HTMLDivElement>(null);
  const [draft, setDraft] = useState<string | null>(null);

  const commit = () => {
    const trimmed = draft?.trim();
    if (trimmed && trimmed !== name) onRename?.(trimmed);
    setDraft(null);
  };
  const items: MenuItem[] = [
    ...(onRename ? [{ id: "rename", label: t("tree.rename"), icon: Pencil, onSelect: () => setDraft(name) }] : []),
    ...actions,
  ];

  return (
    <div className="tree-node-row" ref={row}>
      {draft !== null ? (
        <input
          type="text"
          className="tree-rename-input"
          value={draft}
          autoFocus
          aria-label={t("tree.rename")}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") commit();
            if (e.key === "Escape") setDraft(null);
          }}
        />
      ) : (
        <NavLink
          to={to}
          end
          // The address says which of several is open, the link's own check only
          // that it is one of them.
          aria-current={current === false ? "false" : "page"}
          className={({ isActive }) => `tree-node${(current ?? true) && isActive ? " active" : ""}`}
          onDoubleClick={onRename && (() => setDraft(name))}
          title={onRename ? t("tree.renameHint", { name }) : name}
        >
          <Icon size={16} strokeWidth={1.75} />
          <span className="tree-node-label">{name}</span>
          {detail && <span className="tree-node-detail">{detail}</span>}
        </NavLink>
      )}
      {items.length > 0 && (
        <Menu
          className="icon-button tree-menu"
          label={t("tree.actions", { name })}
          trigger={<MoreVertical size={16} aria-hidden="true" />}
          items={items}
          contextArea={row}
        />
      )}
    </div>
  );
}

/** One analysis, of a laminate or - without an owner - of the project. */
function CalculationNode({ entry, ownerId }: { entry: CalculationEntry; ownerId?: string }) {
  const t = useT();
  const active = useAtomValue(activeAnalysisIndex(entry.kind, ownerId));
  const of = useCalculationActions();
  return (
    <li>
      <TreeRow
        {...of({ kind: entry.kind, ownerId, index: entry.index })}
        name={entry.name || t(MODULE_REGISTRY[entry.kind].labelKey)}
        current={entry.index === active}
      />
    </li>
  );
}

/** A module of the project: its analyses where it keeps some, else itself. */
function ProjectModuleNodes({ mod }: { mod: ModuleDefinition }) {
  const t = useT();
  const entries = useAtomValue(analysesOf(mod.id));
  if (!isAnalysisKind(mod.id)) {
    return (
      <li>
        <TreeRow to={modulePath(mod)} icon={mod.icon} name={t(mod.labelKey)} actions={[]} />
      </li>
    );
  }
  return entries.map(({ name }, index) => <CalculationNode key={index} entry={{ kind: mod.id, index, name }} />);
}

function LaminateNode({ id }: { id: string }) {
  const t = useT();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const store = useStore();
  const [config, setConfig] = useAtom(laminateConfigFamily(id));
  const activeCase = useAtomValue(activeLoadCaseFamily(id));
  const selectCase = useSetAtom(selectedLoadCaseFamily(id));
  const calculations = useAtomValue(laminateCalculationsFamily(id)).filter((entry) => isAvailable(entry.kind));
  const hidden = useAtomValue(hiddenCalculationsFamily(id));
  const duplicate = useSetAtom(duplicateLaminateAtom);
  const remove = useSetAtom(deleteLaminateAtom);
  const addLoadCase = useSetAtom(addLoadCaseAtom);
  const removeLoadCase = useSetAtom(removeLoadCaseAtom);
  const addVariant = useSetAtom(addColumnAtom);
  const calculationMenu = useCalculationMenu(id);

  const cases = loadCasesOf(config);
  const cltPath = modulePath(MODULE_REGISTRY.clt, id);
  const notation = shortStackNotation(
    config.layers.map((l) => l.angle),
    config.symmetric,
    config.withMiddleLayer,
  );

  const copyToCompare = () => {
    const copyId = duplicate(id);
    addVariant({ laminateId: id, loadCaseId: activeCase.id });
    addVariant({ laminateId: copyId, loadCaseId: loadCasesOf(store.get(laminateConfigFamily(copyId)))[0].id });
    navigate(`/laminates/${copyId}`);
  };

  return (
    <li>
      <TreeRow
        to={`/laminates/${id}`}
        icon={Layers}
        name={config.name}
        detail={notation}
        onRename={(name) => setConfig((c) => ({ ...c, name }))}
        actions={[
          { id: "copy", label: t("laminate.duplicate"), icon: Copy, onSelect: () => navigate(`/laminates/${duplicate(id)}`) },
          { id: "compare", label: t("laminate.copyToCompare"), hint: t("laminate.copyToCompare.hint"), icon: Columns3, onSelect: copyToCompare },
          {
            id: "delete",
            label: t("laminate.delete"),
            icon: Trash2,
            danger: true,
            onSelect: () => {
              remove(id);
              navigate("/");
            },
          },
        ]}
      />
      <ul className="tree-children">
        {cases.map((loadCase, i) => (
          <li key={loadCase.id}>
            <TreeRow
              to={cases.length > 1 ? modulePath(MODULE_REGISTRY.clt, id, i) : cltPath}
              icon={Calculator}
              name={loadCase.name}
              current={loadCase.id === activeCase.id}
              onRename={(name) =>
                setConfig((c) => ({
                  ...c,
                  loadCases: loadCasesOf(c).map((lc) => (lc.id === loadCase.id ? { ...lc, name } : lc)),
                }))
              }
              actions={[
                {
                  id: "copy",
                  label: t("loadCase.copy"),
                  icon: Copy,
                  onSelect: () => {
                    selectCase(loadCase.id);
                    addLoadCase(id);
                    if (pathname !== cltPath) navigate(cltPath);
                  },
                },
                {
                  id: "compare",
                  label: t("comparison.tree.add"),
                  icon: Columns3,
                  onSelect: () => {
                    addVariant({ laminateId: id, loadCaseId: loadCase.id });
                    navigate("/modules/compare");
                  },
                },
                {
                  id: "delete",
                  label: t("loadCase.remove"),
                  icon: Trash2,
                  danger: true,
                  disabled: cases.length < 2,
                  onSelect: () => removeLoadCase({ laminateId: id, loadCaseId: loadCase.id }),
                },
              ]}
            />
          </li>
        ))}
        {calculations.map((entry) => (
          <CalculationNode key={`${entry.kind}-${entry.index}`} entry={entry} ownerId={id} />
        ))}
        {hidden > 0 && (
          <li className="tree-note">{t(hidden === 1 ? "tree.hidden.one" : "tree.hidden.other", { count: hidden })}</li>
        )}
        <li>
          <Menu
            className="tree-add"
            label={t("calculation.add")}
            trigger={
              <>
                <Plus size={14} aria-hidden="true" /> {t("calculation.add")}
              </>
            }
            items={calculationMenu}
          />
        </li>
      </ul>
    </li>
  );
}

function SectionHead({ title, children }: { title: string; children?: React.ReactNode }) {
  return (
    <div className="tree-section-header">
      <h3>{title}</h3>
      {children}
    </div>
  );
}

/** Fibres or matrices. Only shown when the project has some: most projects
 *  never do, and two empty headings above the materials told a newcomer that
 *  this is where one starts. Adding the first is in the materials' menu. */
function ConstituentSection<T extends { id: string; name: string }>({
  title,
  route,
  icon,
  items,
  setItems,
}: {
  title: string;
  route: string;
  icon: LucideIcon;
  items: T[];
  setItems: (update: (items: T[]) => T[]) => void;
}) {
  const t = useT();
  const dependentsOf = useAtomValue(dependentMaterialsAtom);
  if (items.length === 0) return null;
  return (
    <section className="tree-section">
      <SectionHead title={title} />
      <ul className="tree-list">
        {items.map((item) => {
          const dependents = dependentsOf(item.id);
          return (
            <li key={item.id}>
              <TreeRow
                to={`${route}/${item.id}`}
                icon={icon}
                name={item.name}
                onRename={(name) => setItems((list) => list.map((e) => (e.id === item.id ? { ...e, name } : e)))}
                actions={[
                  {
                    id: "delete",
                    label: t("constituent.delete"),
                    hint:
                      dependents.length > 0
                        ? t("constituent.usedBy", { count: dependents.length, names: dependents.map((m) => m.name).join(", ") })
                        : undefined,
                    icon: Trash2,
                    danger: true,
                    disabled: dependents.length > 0,
                    onSelect: () => setItems((list) => list.filter((e) => e.id !== item.id)),
                  },
                ]}
              />
            </li>
          );
        })}
      </ul>
    </section>
  );
}

export function ProjectTree() {
  const t = useT();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const laminateIds = useAtomValue(laminateIdsAtom);
  const [materials, setMaterials] = useAtom(materialsAtom);
  const [fibres, setFibres] = useAtom(fibresAtom);
  const [matrices, setMatrices] = useAtom(matricesAtom);
  const usedMaterialIds = useAtomValue(usedMaterialIdsAtom);
  const addLaminate = useSetAtom(addLaminateAtom);
  const studies = useAtomValue(studiesAtom);
  const addStudy = useSetAtom(addStudyAtom);
  const addAnalysis = useSetAtom(addAnalysisAtom);
  // In the order the section always had: comparing first.
  const projectModules = availableModules("project");

  const addMaterial = () => {
    const created = { ...defaultMaterial(), id: crypto.randomUUID(), name: t("default.materialName", { nr: materials.length + 1 }) };
    setMaterials((ms) => [...ms, created]);
    navigate(`/materials/${created.id}`);
  };
  const addFibre = () => {
    const created = defaultFibre(crypto.randomUUID(), t("default.fibreName", { nr: fibres.length + 1 }));
    setFibres((list) => [...list, created]);
    navigate(`/fibres/${created.id}`);
  };
  const addMatrix = () => {
    const created = defaultMatrix(crypto.randomUUID(), t("default.matrixName", { nr: matrices.length + 1 }));
    setMatrices((list) => [...list, created]);
    navigate(`/matrices/${created.id}`);
  };
  const duplicateMaterial = (id: string) => {
    const at = materials.findIndex((m) => m.id === id);
    const source = materials[at];
    const copy = {
      ...source,
      id: crypto.randomUUID(),
      name: t("default.copy", { name: source.name }),
      additional_values: { ...source.additional_values },
    };
    setMaterials((ms) => [...ms.slice(0, at + 1), copy, ...ms.slice(at + 1)]);
    navigate(`/materials/${copy.id}`);
  };
  const newStudy = (kind: "matrix" | "sweep") => {
    const id = historyStep(t("history.label.studies"), () => addStudy({ kind, laminateId: laminateIds[0] ?? "" }));
    navigate(`/studies/${id}`);
  };

  return (
    <nav className="project-tree" aria-label={t("tree.title")}>
      <ConstituentSection title={t("nav.fibres")} route="/fibres" icon={Spline} items={fibres} setItems={setFibres} />
      <ConstituentSection title={t("nav.matrices")} route="/matrices" icon={Droplet} items={matrices} setItems={setMatrices} />

      <section className="tree-section">
        <SectionHead title={t("nav.materials")}>
          <Menu
            label={t("material.add")}
            trigger={<Plus size={16} aria-hidden="true" />}
            items={[
              { id: "catalog", label: t("catalog.open"), icon: Library, onSelect: () => navigate("/materials/database") },
              { id: "material", label: t("material.add"), icon: Diamond, onSelect: addMaterial },
              { id: "fibre", label: t("fibre.add"), icon: Spline, onSelect: addFibre, group: t("nav.micromechanics") },
              { id: "matrix", label: t("matrix.add"), icon: Droplet, onSelect: addMatrix, group: t("nav.micromechanics") },
            ]}
          />
        </SectionHead>
        <ul className="tree-list">
          {materials.map((m) => {
            const inUse = usedMaterialIds.has(m.id);
            return (
              <li key={m.id}>
                <TreeRow
                  to={`/materials/${m.id}`}
                  icon={Diamond}
                  name={m.name}
                  onRename={(name) => setMaterials((ms) => ms.map((e) => (e.id === m.id ? { ...e, name } : e)))}
                  actions={[
                    ...availableModules("material").map((mod) => ({
                      id: mod.id,
                      label: t(mod.labelKey),
                      icon: mod.icon,
                      onSelect: () => navigate(modulePath(mod, m.id)),
                    })),
                    { id: "copy", label: t("material.duplicate"), icon: Copy, onSelect: () => duplicateMaterial(m.id) },
                    {
                      id: "delete",
                      label: t("material.delete"),
                      hint: inUse ? t("material.delete.inUse") : materials.length <= 1 ? t("material.delete.last") : undefined,
                      icon: Trash2,
                      danger: true,
                      disabled: inUse || materials.length <= 1,
                      onSelect: () => {
                        setMaterials((ms) => ms.filter((e) => e.id !== m.id));
                        navigate("/");
                      },
                    },
                  ]}
                />
              </li>
            );
          })}
        </ul>
      </section>

      <section className="tree-section">
        <SectionHead title={t("nav.laminates")}>
          <button
            type="button"
            className="icon-button"
            onClick={() => navigate(`/laminates/${addLaminate()}`)}
            aria-label={t("laminate.add")}
            title={t("laminate.add")}
          >
            <Plus size={16} />
          </button>
        </SectionHead>
        <ul className="tree-list">
          {laminateIds.map((id) => (
            <LaminateNode key={id} id={id} />
          ))}
        </ul>
      </section>

      {/* About several laminates at once, so under none of them. */}
      <section className="tree-section">
        <SectionHead title={t("nav.compareOptimize")}>
          <Menu
            label={t("study.add")}
            trigger={<Plus size={16} aria-hidden="true" />}
            items={[
              { id: "matrix", label: t("study.newMatrix"), icon: Grid3x3, onSelect: () => newStudy("matrix") },
              { id: "sweep", label: t("study.newSweep"), icon: ChartSpline, onSelect: () => newStudy("sweep") },
              ...projectModules.filter((mod) => isAnalysisKind(mod.id)).map((mod) => ({
                id: mod.id,
                label: t(mod.labelKey),
                hint: t(mod.descriptionKey),
                icon: mod.icon,
                group: t("calculation.add"),
                onSelect: () => {
                  historyStep(t("calculation.add"), () => addAnalysis({ kind: mod.id, label: t(mod.labelKey) }));
                  if (pathname !== modulePath(mod)) navigate(modulePath(mod));
                },
              })),
            ]}
          />
        </SectionHead>
        <ul className="tree-list">
          {projectModules.map((mod) => (
            <ProjectModuleNodes key={mod.id} mod={mod} />
          ))}
          {studies.map((study) => (
            <li key={study.id}>
              <TreeRow
                to={`/studies/${study.id}`}
                icon={study.kind === "sweep" ? ChartSpline : Grid3x3}
                name={study.name}
                actions={[]}
              />
            </li>
          ))}
        </ul>
      </section>
    </nav>
  );
}
