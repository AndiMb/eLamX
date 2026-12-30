import { useState, type ReactNode } from "react";
import { atom, useAtomValue } from "jotai";
import type { EdgeSupport } from "../../lib/generated/EdgeSupport";
import type { SandwichInfo } from "../../lib/generated/SandwichInfo";
import type { SandwichInput } from "../../lib/generated/SandwichInput";
import type { SandwichPanel } from "../../lib/generated/SandwichPanel";
import type { QuantityCategory } from "../../lib/units";
import { laminateConfigFamily, laminateIdsAtom } from "../../store/laminateAtoms";
import { useT } from "../../i18n";
import { Info } from "../Info";
import { Field as LabelledField, FieldSelect } from "../Field";
import { Quantity } from "../Quantity";
import { SafeNumberInput } from "../SafeNumberInput";
import { Tabs } from "../Tabs";

type NumberField = { [K in keyof SandwichInput]: SandwichInput[K] extends number ? K : never }[keyof SandwichInput];
type Tab = "structure" | "core" | "loads";

const laminateNamesAtom = atom((get) => get(laminateIdsAtom).map((id) => ({ id, name: get(laminateConfigFamily(id)).name })));

/** Formula symbol and unit of each core property, in eLamX's order. The numbers are
 *  small and stand as entered: rounded like the stresses of a laminate, a strength of
 *  0.76 would read 0.8. */
const CORE: [NumberField, ReactNode, "MPa" | "" | "density"][] = [
  ["core_el", <>E<sub>L</sub></>, "MPa"],
  ["core_ew", <>E<sub>W</sub></>, "MPa"],
  ["core_et", <>E<sub>T</sub></>, "MPa"],
  ["core_nulw", <>ν<sub>LW</sub></>, ""],
  ["core_glw", <>G<sub>LW</sub></>, "MPa"],
  ["core_glt", <>G<sub>LT</sub></>, "MPa"],
  ["core_gwt", <>G<sub>WT</sub></>, "MPa"],
  ["core_tension", <>R<sub>T</sub><sup>+</sup></>, "MPa"],
  ["core_compression", <>R<sub>T</sub><sup>−</sup></>, "MPa"],
  ["core_shear_l", <>R<sub>LT</sub></>, "MPa"],
  ["core_shear_w", <>R<sub>WT</sub></>, "MPa"],
  ["core_density", <>ρ</>, "density"],
];

export function SandwichInputs({
  panel,
  info,
  onChange,
}: {
  panel: SandwichPanel;
  info: SandwichInfo | null;
  onChange: (change: (panel: SandwichPanel) => SandwichPanel) => void;
}) {
  const t = useT();
  const [tab, setTab] = useState<Tab>("structure");
  const { values } = panel;
  const set = (change: Partial<SandwichInput>) => onChange((p) => ({ ...p, values: { ...p.values, ...change } }));

  const number = (field: NumberField, category: QuantityCategory, label: ReactNode, tip?: string, signed = false) => (
    <Field key={field} label={label} about={typeof label === "string" ? label : undefined} tip={tip}>
      <Quantity category={category} value={values[field]} signed={signed} onChange={(v) => set({ [field]: v })} />
    </Field>
  );
  const plain = (field: NumberField, unit: string, label: ReactNode, about: string, tip?: string, signed = false) => (
    <Field key={field} label={label} about={about} tip={tip}>
      <SafeNumberInput value={values[field]} unit={unit} signed={signed} onChange={(v) => set({ [field]: v })} />
    </Field>
  );

  return (
    <>
      <div className="sandwich-tabs">
        <Tabs
          label={t("sandwich.label")}
          tabs={(["structure", "core", "loads"] as const).map((id) => ({ id, label: t(`sandwich.tab.${id}`) }))}
          value={tab}
          onChange={setTab}
        />
      </div>
      {tab === "structure" && (
        <div className="sandwich-fields">
          <Field wide label={t("sandwich.input.structure")}>
            <Select
              value={values.structure}
              options={(["plate", "bending"] as const).map((id) => [id, t(`sandwich.structure.${id}`)])}
              onChange={(structure) => set({ structure })}
            />
          </Field>
          {number("length", "thickness", t("sandwich.input.length"), t("sandwich.input.length.tip"))}
          {number("width", "thickness", t("sandwich.input.width"), t("sandwich.input.width.tip"))}
          <Field wide label={t("sandwich.input.upper")} tip={t("sandwich.input.upper.tip")}>
            <LaminateSelect value={panel.upper_laminate} onChange={(id) => onChange((p) => ({ ...p, upper_laminate: id }))} />
          </Field>
          <label className="sandwich-mirrored" title={t("sandwich.input.mirrored.tip")}>
            <input type="checkbox" checked={panel.mirrored} onChange={(e) => onChange((p) => ({ ...p, mirrored: e.target.checked }))} />
            {t("sandwich.mirrored")}
          </label>
          <Field wide label={t("sandwich.input.lower")} tip={t("sandwich.input.lower.tip")}>
            <LaminateSelect
              disabled={panel.mirrored}
              value={panel.mirrored ? panel.upper_laminate : panel.lower_laminate}
              onChange={(id) => onChange((p) => ({ ...p, lower_laminate: id }))}
            />
          </Field>
          {number("core_thickness", "thickness", t("sandwich.input.core_thickness"))}
          <Field label={t("sandwich.input.mesh")} tip={t("sandwich.input.mesh.tip")}>
            <Select
              value={values.mesh}
              options={(["coarse", "medium", "fine"] as const).map((id) => [id, t(`sandwich.mesh.${id}`)])}
              onChange={(mesh) => set({ mesh })}
            />
          </Field>
        </div>
      )}

      {tab === "core" && (
        <>
          <div className="sandwich-fields">
            <Field wide label={t("sandwich.input.template")} tip={t("sandwich.input.template.tip")}>
              <TemplateSelect info={info} values={values} onChange={set} />
            </Field>
          </div>
          <div className="sandwich-symbols">
            {t("sandwich.core.symbols")}
            <Info about={t("sandwich.core.symbols")}>
              <dl className="sandwich-explained">
                {CORE.map(([field, symbol]) => (
                  <div key={field}>
                    <dt>{symbol}</dt>
                    <dd>{t(`sandwich.input.${field}.tip` as "sandwich.input.core_el.tip")}</dd>
                  </div>
                ))}
              </dl>
            </Info>
          </div>
          <div className="sandwich-fields core">
            {CORE.map(([field, symbol, unit]) => (
              <Field key={field} title={t(`sandwich.input.${field}.tip` as "sandwich.input.core_el.tip")} label={symbol}>
                {unit === "density" ? (
                  <Quantity category="density" value={values[field]} onChange={(v) => set({ [field]: v })} />
                ) : (
                  <SafeNumberInput unit={unit} value={values[field]} onChange={(v) => set({ [field]: v })} />
                )}
              </Field>
            ))}
            {number("core_cell", "thickness", t("sandwich.input.core_cell"), t("sandwich.input.core_cell.tip"))}
            {number("core_angle", "angle", t("sandwich.input.core_angle"), t("sandwich.input.core_angle.tip"), true)}
          </div>
        </>
      )}

      {tab === "loads" && (
        <div className="sandwich-fields">
          {values.structure === "plate" ? (
            <>
              {([0, 1, 2, 3] as const).map((i) => (
                <Field key={i} label={t(`sandwich.input.edge${i}`)}>
                  <Select
                    value={values.edges[i]}
                    options={(["free", "simple", "clamped"] as const).map((id) => [id, t(`sandwich.support.${id}`)])}
                    onChange={(support) => set({ edges: values.edges.map((e, k) => (k === i ? support : e)) as [EdgeSupport, EdgeSupport, EdgeSupport, EdgeSupport] })}
                  />
                </Field>
              ))}
              {plain("pressure", "N/mm²", t("sandwich.input.pressure"), t("sandwich.input.pressure"), t("sandwich.input.pressure.tip"), true)}
              {plain("nx", "N/mm", <>n<sub>x</sub></>, "n_x", t("sandwich.input.nx.tip"), true)}
              {plain("ny", "N/mm", <>n<sub>y</sub></>, "n_y", t("sandwich.input.ny.tip"), true)}
              {plain("nxy", "N/mm", <>n<sub>xy</sub></>, "n_xy", t("sandwich.input.nxy.tip"), true)}
            </>
          ) : (
            <>
              {number("support_span", "thickness", t("sandwich.input.support_span"))}
              {number("load_span", "thickness", t("sandwich.input.load_span"), t("sandwich.input.load_span.tip"))}
              {plain("force", "N", t("sandwich.input.force"), t("sandwich.input.force"), t("sandwich.input.force.tip"), true)}
              {number("pad_width", "thickness", t("sandwich.input.pad_width"), t("sandwich.input.pad_width.tip"))}
            </>
          )}
        </div>
      )}
    </>
  );
}

function Field({
  label,
  about,
  tip,
  title,
  wide = false,
  children,
}: {
  title?: string;
  label: ReactNode;
  /** The label as plain text, where it is not. */
  about?: string;
  tip?: string;
  wide?: boolean;
  children: ReactNode;
}) {
  // The explanation is beside the label, not in it: a tap on it must not go to the field
  return (
    <div className={wide ? "sandwich-field wide" : "sandwich-field"}>
      <LabelledField label={<span className="sandwich-field-name">{label}</span>} title={title}>
        {children}
      </LabelledField>
      {tip && (
        <Info about={about ?? String(label)}>
          <p>{tip}</p>
        </Info>
      )}
    </div>
  );
}

function Select<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: readonly (readonly [T, string])[];
  onChange: (value: T) => void;
}) {
  return (
    <FieldSelect value={value} onChange={(e) => onChange(e.target.value as T)}>
      {options.map(([id, text]) => (
        <option key={id} value={id}>
          {text}
        </option>
      ))}
    </FieldSelect>
  );
}

/** A laminate that is gone keeps its place in the list, so that the field says so
 *  instead of showing another one. */
function LaminateSelect({ value, disabled, onChange }: { value: string | null; disabled?: boolean; onChange: (id: string | null) => void }) {
  const t = useT();
  const laminates = useAtomValue(laminateNamesAtom);
  const gone = value !== null && !laminates.some((l) => l.id === value);
  return (
    <FieldSelect value={value ?? ""} disabled={disabled} aria-invalid={gone || undefined} onChange={(e) => onChange(e.target.value || null)}>
      <option value="">{t("sandwich.noLaminate")}</option>
      {gone && <option value={value}>{t("sandwich.laminate.gone")}</option>}
      {laminates.map(({ id, name }) => (
        <option key={id} value={id}>
          {name}
        </option>
      ))}
    </FieldSelect>
  );
}

function TemplateSelect({ info, values, onChange }: { info: SandwichInfo | null; values: SandwichInput; onChange: (change: Partial<SandwichInput>) => void }) {
  const t = useT();
  const templates = info?.templates ?? [];
  const current = templates.find(({ values: v }) => Object.entries(v).every(([field, value]) => values[field as NumberField] === value));
  return (
    <FieldSelect
      value={current?.id ?? ""}
      onChange={(e) => {
        const chosen = templates.find((template) => template.id === e.target.value);
        if (chosen) onChange(chosen.values);
      }}
    >
      <option value="">{t("sandwich.template.own")}</option>
      {templates.map(({ id }) => (
        <option key={id} value={id}>
          {t(`sandwich.template.${id}` as "sandwich.template.foam")}
        </option>
      ))}
    </FieldSelect>
  );
}
