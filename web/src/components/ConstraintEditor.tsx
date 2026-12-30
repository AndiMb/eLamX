import {
  BOUNDARY_CONDITIONS,
  RADIUS_TYPES,
  type BoundaryConditionId,
  type ConstraintDto,
  type RadiusTypeId,
} from "../lib/types";
import { Field, FieldSelect } from "./Field";
import { SafeNumberInput } from "./SafeNumberInput";
import { CheckLine } from "./CheckLine";
import { Quantity } from "./Quantity";
import { Sym } from "./Sym";
import { useT } from "../i18n";

const LOADS = [
  ["n_x", "n", "x", "N/mm"],
  ["n_y", "n", "y", "N/mm"],
  ["n_xy", "n", "xy", "N/mm"],
  ["m_x", "m", "x", "N"],
  ["m_y", "m", "y", "N"],
  ["m_xy", "m", "xy", "N"],
  ["delta_t", "ΔT", "", "K"],
  ["delta_h", "Δc", "", undefined],
] as const;

/** The fields of one requirement of the optimisation, by kind. */
export function ConstraintEditor({
  constraint,
  onChange,
}: {
  constraint: ConstraintDto;
  onChange: (next: ConstraintDto) => void;
}) {
  const t = useT();

  if (constraint.kind === "clt") {
    const sheared = Boolean(constraint.transverse?.q_x || constraint.transverse?.q_y);
    return (
      <>
        <div className="field-grid">
          {LOADS.map(([key, base, sub, unit]) => (
            <Field key={key} label={<Sym base={base} sub={sub} />}>
              <SafeNumberInput
                signed
                unit={unit}
                value={constraint.loads[key]}
                onChange={(v) => onChange({ ...constraint, loads: { ...constraint.loads, [key]: v } })}
              />
            </Field>
          ))}
          {(["q_x", "q_y"] as const).map((key) => (
            <Field key={key} label={<Sym base="Q" sub={key.slice(2)} />}>
              <SafeNumberInput
                signed
                unit="N/mm"
                value={constraint.transverse?.[key] ?? 0}
                onChange={(v) => {
                  const { transverse, ...rest } = constraint;
                  const next = { q_x: 0, q_y: 0, ...transverse, [key]: v };
                  // None is nothing to keep, as in a load case.
                  onChange(next.q_x === 0 && next.q_y === 0 ? rest : { ...rest, transverse: next });
                }}
              />
            </Field>
          ))}
          <CheckLine
            label={t("strength.keep")}
            checked={Boolean(constraint.keep_hygrothermal_constant)}
            onChange={(keep_hygrothermal_constant) => onChange({ ...constraint, keep_hygrothermal_constant })}
          />
        </div>
        {sheared && <p className="hint">{t("optimization.constraint.shear")}</p>}
      </>
    );
  }

  if (constraint.kind === "pressure_vessel" || constraint.kind === "tube") {
    const set = (patch: Partial<typeof constraint.input>) =>
      onChange({ ...constraint, input: { ...constraint.input, ...patch } } as ConstraintDto);
    const { input } = constraint;
    return (
      <div className="field-grid">
        <Field label={t("vessel.pressure")}>
          <SafeNumberInput signed unit="MPa" value={constraint.input.pressure} onChange={(pressure) => set({ pressure })} />
        </Field>
        <Field label={t("comparison.opt.radius")}>
          <Quantity category="thickness" value={constraint.input.radius} onChange={(radius) => set({ radius })} />
        </Field>
        <label className="wide">
          <span className="field-label">{t("vessel.radiusType")}</span>
          <select
            value={constraint.input.radius_type}
            onChange={(e) => set({ radius_type: e.target.value as RadiusTypeId })}
          >
            {RADIUS_TYPES.map((r) => (
              <option key={r.id} value={r.id}>
                {t(r.labelKey)}
              </option>
            ))}
          </select>
        </label>
        {constraint.kind === "tube" ? (
          <>
            <Field label={t("constraint.tube.length")}>
              <Quantity category="thickness" value={input.length ?? 0} onChange={(length) => set({ length })} />
            </Field>
            <Field label={t("constraint.tube.force")}>
              <SafeNumberInput signed unit="N" value={input.axial_force ?? 0} onChange={(axial_force) => set({ axial_force })} />
            </Field>
            <Field label={t("constraint.tube.moment")}>
              <SafeNumberInput signed unit="N·mm" value={input.bending_moment ?? 0} onChange={(bending_moment) => set({ bending_moment })} />
            </Field>
            <Field label={t("constraint.tube.torque")}>
              <SafeNumberInput signed unit="N·mm" value={input.torque ?? 0} onChange={(torque) => set({ torque })} />
            </Field>
            <CheckLine
              label={t("constraint.tube.endCaps")}
              checked={input.end_caps ?? true}
              onChange={(end_caps) => set({ end_caps })}
            />
          </>
        ) : (
          input.pressure < 0 && <p className="hint">{t("constraint.pressureVessel.noBuckling")}</p>
        )}
      </div>
    );
  }

  // Buckling and deformation share their plate geometry and edges.
  const plate = constraint.input;
  const setPlate = (patch: Record<string, unknown>) =>
    onChange({ ...constraint, input: { ...plate, ...patch } } as ConstraintDto);
  const edges = (key: "bc_x" | "bc_y") => (
    <FieldSelect value={plate[key]} onChange={(e) => setPlate({ [key]: e.target.value as BoundaryConditionId })}>
      {BOUNDARY_CONDITIONS.map((bc) => (
        <option key={bc} value={bc}>
          {bc}: {t(`buckling.bc.${bc}`)}
        </option>
      ))}
    </FieldSelect>
  );

  return (
    <div className="field-grid">
      <Field label="a (x)">
        <Quantity category="thickness" value={plate.length} onChange={(v) => setPlate({ length: v })} />
      </Field>
      <Field label="b (y)">
        <Quantity category="thickness" value={plate.width} onChange={(v) => setPlate({ width: v })} />
      </Field>
      <Field label={t("buckling.bcX")}>{edges("bc_x")}</Field>
      <Field label={t("buckling.bcY")}>{edges("bc_y")}</Field>
      {constraint.kind === "buckling" ? (
        (["n_x", "n_y", "n_xy"] as const).map((key) => (
          <Field key={key} label={<Sym base="n" sub={key.slice(2)} />}>
            <SafeNumberInput signed unit="N/mm" value={constraint.input[key]} onChange={(v) => setPlate({ [key]: v })} />
          </Field>
        ))
      ) : (
        <>
          <DeflectionLoad constraint={constraint} setPlate={setPlate} />
          <Field label={<Sym base="w" sub="zul" />}>
            <Quantity
              category="thickness"
              value={constraint.input.max_displacement_z}
              onChange={(v) => setPlate({ max_displacement_z: v })}
            />
          </Field>
        </>
      )}
    </div>
  );
}

/** One pressure can be typed in here. Loads taken over from a laminate may be
 *  several, or points, and are then left as they are. */
function DeflectionLoad({
  constraint,
  setPlate,
}: {
  constraint: Extract<ConstraintDto, { kind: "deformation" }>;
  setPlate: (patch: Record<string, unknown>) => void;
}) {
  const t = useT();
  const { loads } = constraint.input;
  const only = loads[0];
  if (loads.length > 1 || only?.kind === "Point") {
    return <p className="hint">{t("comparison.opt.loads", { count: loads.length })}</p>;
  }
  return (
    <Field label="q">
      <SafeNumberInput
        signed
        unit="MPa"
        value={only?.force ?? 0}
        onChange={(force) => setPlate({ loads: [{ kind: "Surface", name: only?.name ?? "q", force }] })}
      />
    </Field>
  );
}
