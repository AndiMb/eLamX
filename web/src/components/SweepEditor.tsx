import { useAtomValue, useSetAtom } from "jotai";
import { laminateConfigFamily, laminateIdsAtom, loadCasesOf } from "../store/laminateAtoms";
import { updateStudyAtom } from "../store/studyAtoms";
import { STUDY_OUTPUTS } from "../lib/study/evaluate";
import {
  defaultVariation,
  LOAD_COMPONENTS,
  VARIATION_KINDS,
  type StudyDef,
  type SweepDef,
  type VariationDef,
  type VariationKind,
} from "../lib/study/model";
import { OUTPUT_INFO } from "../lib/study/outputs";
import { Field } from "./Field";
import { SafeNumberInput } from "./SafeNumberInput";
import { useT, type MessageKey } from "../i18n";

// The definition of a sweep: which laminate under which load case, what is
// varied over which range, and what is read at every point.

const KIND_KEYS: Record<VariationKind, MessageKey> = {
  angle: "study.variation.angle",
  fraction: "study.variation.fraction",
  load: "study.variation.load",
  plate: "study.variation.plate",
  thickness: "study.variation.thickness",
};

type SweepStudy = Extract<StudyDef, { kind: "sweep" }>;

function VariationEditor({
  legend,
  laminateId,
  value,
  onChange,
}: {
  legend: string;
  laminateId: string;
  value: VariationDef;
  onChange: (v: VariationDef) => void;
}) {
  const t = useT();
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const set = (patch: Partial<VariationDef>) => onChange({ ...value, ...patch });
  // Nothing chosen means every ply, and that is what the form then shows. A
  // study that varies no ply is none, so the last one stays chosen.
  const present = config.layers.map((l) => l.id);
  const all = value.layers.length === 0 && (value.kind !== "angle" || value.negated.length === 0);
  const varied = all ? present : value.layers;
  const negated = all ? [] : value.negated;
  const role = (id: string) => (varied.includes(id) ? "plus" : negated.includes(id) ? "minus" : "none");
  const isLast = (id: string) => present.every((x) => x === id || role(x) === "none");
  const setRole = (id: string, next: "plus" | "minus" | "none") =>
    set({
      layers: next === "plus" ? [...varied.filter((x) => x !== id), id] : varied.filter((x) => x !== id),
      negated: next === "minus" ? [...negated.filter((x) => x !== id), id] : negated.filter((x) => x !== id),
    });

  return (
    <fieldset>
      <legend>{legend}</legend>
      <div className="field-grid">
        <label>
          <span className="field-label">{t("study.variation.kind")}</span>
          <select
            value={value.kind}
            onChange={(e) => {
              const kind = e.target.value as VariationKind;
              // A new kind brings its own sensible range; the layer choice stays.
              onChange({ ...defaultVariation(kind), layers: value.layers, negated: value.negated });
            }}
          >
            {VARIATION_KINDS.map((k) => (
              <option key={k} value={k}>
                {t(KIND_KEYS[k])}
              </option>
            ))}
          </select>
        </label>
        {value.kind === "load" && (
          <label>
            <span className="field-label">{t("study.variation.component")}</span>
            <select value={value.component} onChange={(e) => set({ component: e.target.value as VariationDef["component"] })}>
              {LOAD_COMPONENTS.map((c) => (
                <option key={c} value={c}>
                  {c === "factor" ? t("study.variation.factor") : c.replace("_", "")}
                </option>
              ))}
            </select>
          </label>
        )}
        {value.kind === "plate" && (
          <label>
            <span className="field-label">{t("study.variation.dim")}</span>
            <select value={value.dim} onChange={(e) => set({ dim: e.target.value as "a" | "b" })}>
              <option value="a">a</option>
              <option value="b">b</option>
            </select>
          </label>
        )}
        {value.kind === "fraction" && (
          <label>
            <span className="field-label">{t("study.variation.family")}</span>
            <select value={value.family} onChange={(e) => set({ family: e.target.value as VariationDef["family"] })}>
              <option value="0">0°</option>
              <option value="45">±45°</option>
              <option value="90">90°</option>
            </select>
          </label>
        )}
        <Field label={t("study.variation.from")}>
          <SafeNumberInput value={value.from} signed onChange={(from) => set({ from })} />
        </Field>
        <Field label={t("study.variation.to")}>
          <SafeNumberInput value={value.to} signed onChange={(to) => set({ to })} />
        </Field>
        <Field label={t("study.variation.steps")}>
          <SafeNumberInput value={value.steps} min={1} max={1000} integer onChange={(steps) => set({ steps })} />
        </Field>
      </div>
      {value.kind === "fraction" && <p className="hint">{t("study.variation.fractionHint")}</p>}
      {(value.kind === "angle" || value.kind === "thickness") && (
        <>
          <p className="hint">{t(value.kind === "angle" ? "study.variation.angleHint" : "study.variation.thicknessHint")}</p>
          <div className="report-checks">
            {config.layers.map((layer, i) =>
              value.kind === "angle" ? (
                <label key={layer.id} className="study-layer-role">
                  <span>
                    {i + 1}. {layer.name} ({layer.angle}°)
                  </span>
                  <select value={role(layer.id)} onChange={(e) => setRole(layer.id, e.target.value as "plus" | "minus" | "none")}>
                    <option value="none" disabled={isLast(layer.id)}>
                      {t("study.variation.keep")}
                    </option>
                    <option value="plus">+θ</option>
                    <option value="minus">−θ</option>
                  </select>
                </label>
              ) : (
                <label key={layer.id} className="inline-check">
                  <input
                    type="checkbox"
                    checked={varied.includes(layer.id)}
                    disabled={varied.includes(layer.id) && varied.length === 1}
                    onChange={() =>
                      set({ layers: varied.includes(layer.id) ? varied.filter((x) => x !== layer.id) : [...varied, layer.id] })
                    }
                  />
                  {i + 1}. {layer.name}
                </label>
              ),
            )}
          </div>
        </>
      )}
    </fieldset>
  );
}

function LaminateOption({ id }: { id: string }) {
  return <option value={id}>{useAtomValue(laminateConfigFamily(id)).name}</option>;
}

export function SweepEditor({ study }: { study: SweepStudy }) {
  const t = useT();
  const update = useSetAtom(updateStudyAtom);
  const ids = useAtomValue(laminateIdsAtom);
  const def = study.sweep;
  const laminateId = ids.includes(def.laminateId) ? def.laminateId : (ids[0] ?? "");
  const config = useAtomValue(laminateConfigFamily(laminateId));
  const set = (patch: Partial<SweepDef>) => update({ ...study, sweep: { ...def, ...patch } });
  const usesFractions = def.x.kind === "fraction" || def.y?.kind === "fraction";

  return (
    <section className="panel study-editor">
      <h2>{t("study.definition")}</h2>
      <div className="field-grid">
        <label className="wide">
          <span className="field-label">{t("study.matrix.laminate")}</span>
          <select
            value={laminateId}
            onChange={(e) =>
              set({
                laminateId: e.target.value,
                loadCaseId: null,
                // Layer choices belong to the old laminate.
                x: { ...def.x, layers: [], negated: [] },
                y: def.y ? { ...def.y, layers: [], negated: [] } : null,
              })
            }
          >
            {ids.map((id) => (
              <LaminateOption key={id} id={id} />
            ))}
          </select>
        </label>
        <label>
          <span className="field-label">{t("study.matrix.loadCase")}</span>
          <select value={def.loadCaseId ?? ""} onChange={(e) => set({ loadCaseId: e.target.value || null })}>
            <option value="">{t("study.sweep.firstLoadCase")}</option>
            {loadCasesOf(config).map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </label>
      </div>

      <VariationEditor legend={t("study.sweep.x")} laminateId={laminateId} value={def.x} onChange={(x) => set({ x })} />

      <label className="inline-check study-second">
        <input type="checkbox" checked={def.y !== null} onChange={(e) => set({ y: e.target.checked ? defaultVariation("plate") : null })} />
        {t("study.sweep.second")}
      </label>
      {def.y && <VariationEditor legend={t("study.sweep.y")} laminateId={laminateId} value={def.y} onChange={(y) => set({ y })} />}

      {usesFractions && (
        <fieldset>
          <legend>{t("study.sweep.pLaminate")}</legend>
          <div className="field-grid">
            <Field label={t("study.sweep.plies")}>
              <SafeNumberInput value={def.plies} min={2} integer onChange={(v) => set({ plies: 2 * Math.round(v / 2) })} />
            </Field>
            {(["0°", "±45°", "90°"] as const).map((label, i) => (
              <Field key={label} label={<>p{label} {t("study.sweep.base")}</>}>
                <SafeNumberInput
                  value={def.fractions[i]}
                  min={0}
                  onChange={(v) => {
                    const next = [...def.fractions] as SweepDef["fractions"];
                    next[i] = v;
                    set({ fractions: next });
                  }}
                />
              </Field>
            ))}
          </div>
          <p className="hint">{t("study.sweep.pHint")}</p>
        </fieldset>
      )}

      <fieldset>
        <legend>{t("study.sweep.outputs")}</legend>
        <div className="report-checks">
          {STUDY_OUTPUTS.map((o) => (
            <label key={o} className="inline-check">
              <input
                type="checkbox"
                checked={def.outputs.includes(o)}
                onChange={() =>
                  set({ outputs: def.outputs.includes(o) ? def.outputs.filter((x) => x !== o) : STUDY_OUTPUTS.filter((x) => x === o || def.outputs.includes(x)) })
                }
              />
              {t(OUTPUT_INFO[o].labelKey)}
            </label>
          ))}
        </div>
        <p className="hint">{t("study.sweep.outputsHint")}</p>
      </fieldset>
    </section>
  );
}
