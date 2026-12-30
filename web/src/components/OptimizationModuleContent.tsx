import { useAtom, useAtomValue, useSetAtom, useStore } from "jotai";
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { FolderInput, ListChecks, Play, Plus, Square, Target, Trash2, TriangleAlert } from "lucide-react";
import {
  cancelOptimizationAtom,
  candidateCountAtom,
  defaultConstraint,
  geneticParametersAtom,
  optimizationInputAtom,
  optimizationProblemAtom,
  optimizationStateAtom,
  optimizerAtom,
  resolvedOptimizationInputAtom,
  runOptimizationAtom,
} from "../store/optimizationAtoms";
import { bucklingInputFamily } from "../store/bucklingAtoms";
import { deformationInputFamily } from "../store/deformationAtoms";
import { configuredKey, moduleConfiguredFamily } from "../store/moduleFigureAtoms";
import { hasInvalidInputAtom } from "../store/inputAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { addLaminateAtom, defaultLoadCase, laminateConfigFamily, laminateIdsAtom, loadCasesOf, type LoadCase } from "../store/laminateAtoms";
import { atom } from "jotai";
import {
  anglesText,
  DEFAULT_PLIES,
  isSymmetric,
  METHODS,
  parseAngles,
  type OptimizationQuestion,
  type OptimizationSetup,
} from "../lib/optimization/setup";
import { MAX_CANDIDATES } from "../lib/optimization/search";
import equal from "fast-deep-equal";
import { historyStep } from "../lib/history";
import type { Candidate } from "../lib/generated/Candidate";
import { LOAD_FIELDS } from "../lib/constants";
import {
  CONSTRAINT_KINDS,
  CRITERIA,
  criterionName,
  emptyLoads,
  OPTIMIZERS,
  type ConstraintDto,
  type CriterionId,
  type OptimizationProgress,
  type OptimizerKindId,
} from "../lib/types";
import { formatEditable } from "../lib/numberFormat";
import { MODULE_REGISTRY } from "../lib/moduleRegistry";
import { BackLink } from "./BackLink";
import { ConstraintEditor } from "./ConstraintEditor";
import { CriteriaPopover } from "./CriteriaPopover";
import { Info } from "./Info";
import { InvalidInputNote } from "./InvalidInputNote";
import { Menu, type MenuItem } from "./Menu";
import { OptimizationResult } from "./OptimizationResult";
import { Panel } from "./Panel";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { QuantityDisplay } from "./QuantityDisplay";
import { useReportInvalid } from "./useReportInvalid";
import { SafeNumberInput } from "./SafeNumberInput";
import { useLocale, useT, type MessageKey } from "../i18n";
import "./OptimizationModuleContent.css";

// The one module that searches instead of reporting.
//
// It asks one question - smallest thickness or highest reserve - and four
// things for it: the ply, the loads, the angles and whether the usual rules
// apply. Everything about HOW is searched stands under "Advanced".
//
// It is also the one that does not run on every keystroke: a search is
// hundreds to thousands of full analyses, so there is a button.

/** The angle sets eLamX offers, plus whatever the user types. */
const ANGLE_PRESETS = [
  { key: "standard", labelKey: "optimization.angles.standard", angles: [0, 45, -45, 90] },
  {
    key: "fine",
    labelKey: "optimization.angles.fine",
    angles: [0, 15, -15, 30, -30, 45, -45, 60, -60, 75, -75, 90],
  },
  { key: "crossPly", labelKey: "optimization.angles.crossPly", angles: [0, 90] },
  { key: "angleP1y", labelKey: "optimization.angles.angleP1y", angles: [45, -45] },
] as const satisfies readonly { key: string; labelKey: MessageKey; angles: readonly number[] }[];

const QUESTIONS: { id: OptimizationQuestion; label: MessageKey; hint: MessageKey }[] = [
  { id: "thickness", label: "comparison.opt.question.thickness", hint: "comparison.opt.question.thickness.hint" },
  { id: "reserve", label: "comparison.opt.question.reserve", hint: "comparison.opt.question.reserve.hint" },
];

/** What the project has that a stack could be asked to carry. */
interface ProjectRequirement {
  id: string;
  laminate: string;
  name: string | null;
  /** Null for a load case that prescribes strains: there is no load to carry. */
  constraint: ConstraintDto | null;
}

const projectRequirementsAtom = atom((get): ProjectRequirement[] =>
  get(laminateIdsAtom).flatMap((id) => {
    const config = get(laminateConfigFamily(id));
    const own: ProjectRequirement[] = loadCasesOf(config).map((c) => ({
      id: `${id}|${c.id}`,
      laminate: config.name,
      name: c.name,
      constraint: c.useStrain.some(Boolean)
        ? null
        : {
            kind: "clt",
            loads: {
              ...emptyLoads(),
              ...Object.fromEntries(LOAD_FIELDS.map((field, i) => [field, c.dofValues[i]])),
              delta_t: c.deltaT,
              delta_h: c.deltaH,
            },
            ...(c.keepHygrothermalConstant ? { keep_hygrothermal_constant: true } : {}),
            ...(c.transverse ? { transverse: c.transverse } : {}),
          },
    }));
    if (get(moduleConfiguredFamily(configuredKey("buckling", id)))) {
      own.push({ id: `${id}|buckling`, laminate: config.name, name: null, constraint: { kind: "buckling", input: get(bucklingInputFamily(id)) } });
    }
    if (get(moduleConfiguredFamily(configuredKey("deformation", id)))) {
      own.push({
        id: `${id}|deformation`,
        laminate: config.name,
        name: null,
        constraint: { kind: "deformation", input: get(deformationInputFamily(id)) },
      });
    }
    return own;
  }),
);

const kindLabel = (kind: ConstraintDto["kind"]) => CONSTRAINT_KINDS.find((k) => k.id === kind)!.labelKey;

export function OptimizationModuleContent() {
  const t = useT();
  const navigate = useNavigate();
  const store = useStore();
  const state = useAtomValue(optimizationStateAtom);
  const setup = useAtomValue(resolvedOptimizationInputAtom);
  const optimizer = useAtomValue(optimizerAtom);
  const genetic = useAtomValue(geneticParametersAtom);
  const materials = useAtomValue(materialsAtom);
  const addLaminate = useSetAtom(addLaminateAtom);
  const { result, outcome } = state;
  const stale = outcome !== undefined && (!equal(outcome.setup, setup) || outcome.optimizer !== optimizer);
  const running = state.status === "running";

  /**
   * Turns the answer into a laminate of the project.
   *
   * The whole point of the module: a stacking sequence that stays on this page
   * is a picture of an answer, not an answer. The stored sequence and the
   * symmetry flag go across as they are, so a symmetric result becomes a
   * symmetric laminate with half the plies written down - which is how it
   * would have been typed in. Material, ply thickness and criteria are those
   * of the search, not of the form, which may have been changed since.
   */
  const adopt = (stack: Pick<Candidate, "angles" | "symmetric">, from: OptimizationSetup) => {
    const extra = from.extra_criteria ?? [];
    // The loads it was found for, or its first result would be "no load".
    const project = store.get(projectRequirementsAtom);
    const loadCases = from.constraints.flatMap((constraint, i): LoadCase[] => {
      if (constraint.kind !== "clt") return [];
      const { loads, keep_hygrothermal_constant: keep, transverse } = constraint;
      const name = project.find((p) => p.constraint && equal(p.constraint, constraint))?.name;
      return [
        {
          ...defaultLoadCase(name ?? t("default.loadCaseName", { nr: i + 1 })),
          dofValues: LOAD_FIELDS.map((field) => loads[field]),
          deltaT: loads.delta_t,
          deltaH: loads.delta_h,
          ...(keep ? { keepHygrothermalConstant: true } : {}),
          ...(transverse ? { transverse } : {}),
        },
      ];
    });
    const id = historyStep(t("optimization.adopt"), () => {
      const created = addLaminate(from.material_id);
      store.set(laminateConfigFamily(created), {
        ...store.get(laminateConfigFamily(created)),
        ...(loadCases.length > 0 ? { loadCases } : {}),
        symmetric: stack.symmetric,
        withMiddleLayer: false,
        layers: stack.angles.map((angle, index) => ({
          id: crypto.randomUUID(),
          name: t("default.layerName", { nr: index + 1 }),
          angle,
          thickness: from.thickness,
          materialId: from.material_id,
          criterionId: from.criterion_id as CriterionId,
          ...(extra.length > 0 ? { extraCriteria: extra as CriterionId[] } : {}),
        })),
      });
      return created;
    });
    navigate(`/laminates/${id}`);
  };

  return (
    <>
      <BackLink to="/" label={t("nav.project")} />
      <h1 className="visually-hidden">{t(MODULE_REGISTRY.optimization.labelKey)}</h1>

      <div className="module-split optimization">
        <SearchForm />

        <div className="module-results">
          {state.status === "failed" && (
            <p className="error">{t("optimization.error", { message: state.error ?? "" })}</p>
          )}
          {running && <Running since={state.since} progress={state.progress} />}
          {state.status === "cancelled" && !state.partial && (
            <p className="hint">{t("optimization.cancelled")}</p>
          )}
          {state.status === "done" && !result && outcome && (
            <Panel title={t("comparison.opt.result.none")}>
              {stale && (
                <p className="warning" role="status">
                  <TriangleAlert size={16} aria-hidden="true" /> {t("comparison.opt.stale")}
                </p>
              )}
              <p>
                {t("comparison.opt.noStack", {
                  plies:
                    outcome.setup.question === "reserve"
                      ? (outcome.setup.plies ?? DEFAULT_PLIES)
                      : outcome.setup.max_layers * (isSymmetric(outcome.setup, outcome.optimizer) ? 2 : 1),
                })}
              </p>
            </Panel>
          )}

          {!result && (state.status === "idle" || state.status === "cancelled") && (
            <section className="panel">
              <div className="empty-state">
                <Target size={32} strokeWidth={1.25} />
                <p>{t(setup.question === "reserve" ? "comparison.opt.question.reserve.hint" : "comparison.opt.question.thickness.hint")}</p>
              </div>
            </section>
          )}

          {/* While a new search runs the last answer would only be mistaken
              for its own. */}
          {result && outcome && !running && (
            <OptimizationResult
              outcome={outcome}
              result={result}
              stale={stale}
              cancelled={state.partial === true}
              took={state.took}
              generations={genetic.max_generations}
              density={materials.find((m) => m.id === outcome.setup.material_id)?.rho ?? 0}
              onAdopt={(stack) => adopt(stack, outcome.setup)}
            />
          )}
        </div>
      </div>
    </>
  );
}

/** The search says little about itself; that it is alive, and for how long
 *  already, can always be shown. */
function Running({ since, progress }: { since?: number; progress?: Partial<OptimizationProgress> }) {
  const t = useT();
  const best = progress?.best;
  const cancel = useSetAtom(cancelOptimizationAtom);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const seconds = Math.max(0, Math.round((now - (since ?? now)) / 1000));
  return (
    <Panel className="search-running">
      <div className="search-running-head">
        <span>{t("comparison.opt.running", { seconds })}</span>
        <button type="button" onClick={() => cancel()}>
          <Square size={16} aria-hidden="true" /> {t("comparison.opt.cancel")}
        </button>
      </div>
      {/* How far the end is no search can tell - except the genetic one, which
          knows its generations. */}
      <progress
        aria-label={t("optimization.running")}
        value={progress?.generation?.[0]}
        max={progress?.generation?.[1]}
      />
      {progress?.checked_laminates !== undefined && progress.layer_count !== undefined && (
        <p className="hint">
          {t("optimization.progress.checked", { checked: progress.checked_laminates, layers: progress.layer_count })}
        </p>
      )}
      {best && (
        <p role="status">
          {t("optimization.reserve")}: <QuantityDisplay category="reserveFactor" value={best.min_reserve_factor} /> ·{" "}
          {best.layer_count} {t("optimization.layers")}
        </p>
      )}
    </Panel>
  );
}

function SearchForm() {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(optimizationInputAtom);
  const [editingCriteria, setEditingCriteria] = useState(false);
  const [optimizer, setOptimizer] = useAtom(optimizerAtom);
  const [genetic, setGenetic] = useAtom(geneticParametersAtom);
  const [candidateCount, setCandidateCount] = useAtom(candidateCountAtom);
  const running = useAtomValue(optimizationStateAtom).status === "running";
  const run = useSetAtom(runOptimizationAtom);
  const problem = useAtomValue(optimizationProblemAtom);
  // The angles before must not be searched silently.
  const invalid = useAtomValue(hasInvalidInputAtom);
  const materials = useAtomValue(materialsAtom);
  const project = useAtomValue(projectRequirementsAtom);

  // The same resolution the search itself does, so the form shows the material
  // that will actually be used - see `resolvedOptimizationInputAtom`.
  const materialId = useAtomValue(resolvedOptimizationInputAtom).material_id;
  const question = input.question ?? "thickness";
  const symmetric = isSymmetric(input, optimizer);
  const criteria = [input.criterion_id, ...(input.extra_criteria ?? [])] as CriterionId[];
  const criteriaText = criteria.map((id) => criterionName(id, t)).join(", ");

  const patch = (next: Partial<OptimizationSetup>) => setInput((current) => ({ ...current, ...next }));
  /** The rules pick from what a search has found, and one method finds a single
   *  stack: with it the switch would do next to nothing. */
  const toggleRules = (rules: boolean) => {
    patch({ rules });
    if (rules && METHODS[optimizer].single) setOptimizer("genetic");
  };
  const addConstraint = (constraint: ConstraintDto) =>
    setInput((current) => ({ ...current, constraints: [...current.constraints, constraint] }));

  const projectItems: MenuItem[] = project.map((p) => ({
    id: p.id,
    group: p.laminate,
    label: p.name ?? t(kindLabel(p.constraint!.kind)),
    hint: p.constraint ? undefined : t("comparison.opt.prescribed"),
    disabled: p.constraint === null,
    onSelect: () => p.constraint && addConstraint(structuredClone(p.constraint)),
  }));
  const newItems: MenuItem[] = CONSTRAINT_KINDS.map((k) => ({
    id: k.id,
    label: t(k.labelKey),
    onSelect: () => addConstraint(defaultConstraint(k.id)),
  }));

  return (
    <section className="panel module-input">
      <h2>{t("comparison.opt.question")}</h2>
      <div className="segmented search-question" role="radiogroup" aria-label={t("comparison.opt.question")}>
        {QUESTIONS.map((q) => (
          <button
            key={q.id}
            type="button"
            role="radio"
            aria-checked={question === q.id}
            className={question === q.id ? "active" : undefined}
            title={t(q.hint)}
            onClick={() => patch({ question: q.id })}
          >
            {t(q.label)}
          </button>
        ))}
      </div>
      {question === "reserve" && (
        <div className="field-grid">
          <Field label={t("comparison.opt.plies")}>
            <SafeNumberInput
              value={input.plies ?? DEFAULT_PLIES}
              min={1}
              max={400}
              integer
              onChange={(plies) => patch({ plies })}
            />
          </Field>
        </div>
      )}

      <h3>{t("comparison.opt.material")}</h3>
      <div className="field-grid">
        <label className="wide">
          <span className="field-label">{t("comparison.opt.material")}</span>
          <select value={materialId} onChange={(e) => patch({ material_id: e.target.value })}>
            {materials.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </select>
        </label>
        <Field label={t("comparison.opt.plyThickness")}>
          <Quantity category="thickness" value={input.thickness} onChange={(thickness) => patch({ thickness })} />
        </Field>
        <div className="wide">
          <label htmlFor="optimization-criterion" className="field-label">
            {t("layers.column.criterion")}
          </label>
          {/* The primary criterion, and - as for a ply - further ones
              every candidate is checked against (F2.1). */}
          <span className="criterion-cell">
            <select
              id="optimization-criterion"
              value={input.criterion_id}
              onChange={(e) =>
                patch({
                  criterion_id: e.target.value,
                  extra_criteria: (input.extra_criteria ?? []).filter((x) => x !== e.target.value),
                })
              }
            >
              {CRITERIA.map((c) => (
                <option key={c.id} value={c.id}>
                  {t(c.labelKey)}
                </option>
              ))}
            </select>
            <button
              type="button"
              className={criteria.length > 1 ? "criteria-count has-extra" : "criteria-count"}
              onClick={() => setEditingCriteria(true)}
              aria-label={t("optimization.criteria.open", { list: criteriaText })}
              title={criteriaText}
            >
              {criteria.length > 1 ? `+${criteria.length - 1}` : <ListChecks size={14} aria-hidden="true" />}
            </button>
          </span>
          {editingCriteria && (
            <CriteriaPopover
              title={t("optimization.criteria.title")}
              initial={criteria}
              onApply={(list) => {
                patch({ criterion_id: list[0], extra_criteria: list.slice(1) });
                setEditingCriteria(false);
              }}
              onClose={() => setEditingCriteria(false)}
            />
          )}
        </div>
      </div>

      <h3>
        {t("comparison.opt.requirements")}
        <Info about={t("comparison.opt.requirements")}>{t("optimization.constraints.hint")}</Info>
      </h3>
      {input.constraints.map((constraint, index) => (
        <div className="constraint-card" key={index}>
          <div className="constraint-head">
            <strong>{t(kindLabel(constraint.kind))}</strong>
            <button
              type="button"
              className="icon-button"
              aria-label={t("optimization.constraint.remove")}
              title={t("optimization.constraint.remove")}
              onClick={() => patch({ constraints: input.constraints.filter((_, i) => i !== index) })}
            >
              <Trash2 size={16} />
            </button>
          </div>
          <ConstraintEditor
            constraint={constraint}
            onChange={(next) => patch({ constraints: input.constraints.map((c, i) => (i === index ? next : c)) })}
          />
        </div>
      ))}
      <div className="search-add">
        <Menu
          label={t("comparison.opt.fromProject")}
          className="search-menu"
          trigger={
            <>
              <FolderInput size={16} aria-hidden="true" /> {t("comparison.opt.fromProject")}
            </>
          }
          items={projectItems}
        />
        <Menu
          label={t("comparison.opt.new")}
          className="search-menu"
          trigger={
            <>
              <Plus size={16} aria-hidden="true" /> {t("comparison.opt.new")}
            </>
          }
          items={newItems}
        />
      </div>

      <h3>
        {t("comparison.opt.angles")}
        <Info about={t("comparison.opt.angles")}>{t("comparison.opt.angles.hint")}</Info>
      </h3>
      <AnglesField
        key={locale}
        angles={input.angles}
        onChange={(angles) => patch({ angles })}
      />

      <div className="search-switch">
        <label className="search-check">
          <input type="checkbox" checked={input.rules === true} onChange={(e) => toggleRules(e.target.checked)} />
          {t("comparison.opt.rules")}
        </label>
        <Info about={t("comparison.opt.rules")}>
          <p>{t("comparison.opt.rules.hint")}</p>
          <p>{t("comparison.opt.rules.filter", { count: MAX_CANDIDATES })}</p>
        </Info>
      </div>

      <div className="search-action">
        <InvalidInputNote blocks />
        {problem && (
          <p className="search-line warn" role="status">
            <TriangleAlert size={16} aria-hidden="true" />
            <span>{t(problem.key, problem.params)}</span>
          </p>
        )}
        <button type="button" className="btn-primary search-run" onClick={() => void run()} disabled={running || invalid || problem !== null}>
          <Play size={16} aria-hidden="true" /> {t("comparison.opt.run")}
        </button>
      </div>

      <details className="search-advanced">
        <summary>{t("comparison.opt.advanced")}</summary>
        <div className="field-grid">
          <label className="wide">
            <span className="field-label">{t("optimization.optimizer")}</span>
            <select value={optimizer} onChange={(e) => setOptimizer(e.target.value as OptimizerKindId)}>
              {OPTIMIZERS.map((o) => (
                <option key={o.id} value={o.id}>
                  {t(o.labelKey)}
                </option>
              ))}
            </select>
          </label>
          <p className="hint field-grid-note">
            {t(
              optimizer === "exhaustive"
                ? "comparison.opt.exhaustive.hint"
                : (OPTIMIZERS.find((o) => o.id === optimizer)?.hintKey ?? "optimizer.sequential.hint"),
            )}
          </p>
          {optimizer === "genetic" && (
            <>
              <Field label={t("optimization.generations")}>
                <SafeNumberInput
                  value={genetic.max_generations}
                  min={1}
                  integer
                  onChange={(max_generations) => setGenetic({ ...genetic, max_generations })}
                />
              </Field>
              <Field label={t("optimization.seed")}>
                <SafeNumberInput
                  value={genetic.seed}
                  min={0}
                  integer
                  onChange={(seed) => setGenetic({ ...genetic, seed })}
                />
              </Field>
            </>
          )}
          <Field label={t("optimization.candidates.count")}>
            <SafeNumberInput
              value={candidateCount}
              min={1}
              max={MAX_CANDIDATES}
              integer
              onChange={setCandidateCount}
            />
          </Field>
          {question === "thickness" && (
            <Field label={t("comparison.opt.maxPlies")}>
              {/* The core counts the plies that are written down. */}
              <SafeNumberInput
                value={input.max_layers * (symmetric ? 2 : 1)}
                min={symmetric ? 2 : 1}
                integer
                onChange={(v) => patch({ max_layers: Math.round(symmetric ? v / 2 : v) })}
              />
            </Field>
          )}
        </div>
        <label className="search-check">
          {/* Forced by some requirements, by one method and by the rules. */}
          <input
            type="checkbox"
            checked={symmetric}
            disabled={symmetric && !(input.symmetric && !isSymmetric({ ...input, symmetric: false }, optimizer))}
            onChange={(e) => patch({ symmetric: e.target.checked })}
          />
          {t("optimization.symmetric")}
        </label>
        <p className="hint">{t("comparison.opt.notSaved")}</p>
      </details>
    </section>
  );
}

/** The angles as one line, `0/±45/90`. The text is the user's while they type:
 *  half an angle is no list yet, and must not become one. */
function AnglesField({ angles, onChange }: { angles: number[]; onChange: (angles: number[]) => void }) {
  const t = useT();
  const locale = useLocale();
  const shown = anglesText(angles, (a) => formatEditable(a, locale));
  const [text, setText] = useState<string | null>(null);
  const parsed = text === null ? angles : parseAngles(text);
  // The angles from before the typing: they hold while the text is no list.
  const before = useRef(angles);
  useReportInvalid(parsed === null);
  return (
    <div className="search-angles">
      <input
        type="text"
        value={text ?? shown}
        aria-label={t("comparison.opt.angles")}
        aria-invalid={parsed === null}
        onFocus={() => {
          if (text !== null) return;
          before.current = angles;
          setText(shown);
        }}
        onChange={(e) => {
          setText(e.target.value);
          onChange(parseAngles(e.target.value) ?? before.current);
        }}
        onKeyDown={(e) => {
          if (e.key !== "Escape" || text === null || text === shown) return;
          e.preventDefault();
          setText(anglesText(before.current, (a) => formatEditable(a, locale)));
          onChange(before.current);
        }}
        onBlur={() => setText((current) => (current !== null && parseAngles(current) === null ? current : null))}
      />
      <select
        value=""
        aria-label={t("optimization.angles.preset")}
        onChange={(e) => {
          const preset = ANGLE_PRESETS.find((p) => p.key === e.target.value);
          if (!preset) return;
          setText(null);
          onChange([...preset.angles]);
        }}
      >
        <option value="">{t("optimization.angles.preset")}</option>
        {ANGLE_PRESETS.map((preset) => (
          <option key={preset.key} value={preset.key}>
            {t(preset.labelKey)}
          </option>
        ))}
      </select>
      {parsed === null && <p className="search-line danger">{t("comparison.opt.angles.invalid")}</p>}
    </div>
  );
}
