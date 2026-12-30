import { useState } from "react";
import type { Ansatz } from "../lib/generated/Ansatz";
import { BOUNDARY_CONDITIONS, D_MATRIX_KINDS, MAX_RITZ_TERMS, withAnsatz, type BoundaryConditionId, type DMatrixKindId } from "../lib/types";
import { Info } from "./Info";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { SafeNumberInput } from "./SafeNumberInput";
import { useT } from "../i18n";

export interface PlateBasics {
  length: number;
  width: number;
  bc_x: BoundaryConditionId;
  bc_y: BoundaryConditionId;
  m: number;
  n: number;
  d_matrix: DMatrixKindId;
  ansatz: Ansatz;
}

interface PlateFieldsProps {
  input: PlateBasics;
  onChange: (patch: Partial<PlateBasics>) => void;
}

/** Length and width of a plate, as on the buckling page. */
export function PlateSizeFields({ input, onChange }: PlateFieldsProps) {
  const t = useT();
  return (
    <>
      <Field label={t("plate.length")}>
        <Quantity category="thickness" value={input.length} onChange={(length) => onChange({ length })} />
      </Field>
      <Field label={t("plate.width")}>
        <Quantity category="thickness" value={input.width} onChange={(width) => onChange({ width })} />
      </Field>
    </>
  );
}

/** Supports, D matrix and number of terms: the part of the input every Ritz
 *  analysis of a plate shares. */
export function PlateSupportFields({ input, onChange }: PlateFieldsProps) {
  const t = useT();
  return (
    <>
      {(["bc_x", "bc_y"] as const).map((key) => (
        <label key={key}>
          {t(key === "bc_x" ? "plate.bcX" : "plate.bcY")}
          <select value={input[key]} onChange={(e) => onChange({ [key]: e.target.value as BoundaryConditionId })}>
            {BOUNDARY_CONDITIONS.map((bc) => (
              <option key={bc} value={bc}>
                {bc} — {t(`buckling.bc.${bc}`)}
              </option>
            ))}
          </select>
        </label>
      ))}
      <label className="full">
        {t("plate.dMatrix")}
        <select value={input.d_matrix} onChange={(e) => onChange({ d_matrix: e.target.value as DMatrixKindId })}>
          {D_MATRIX_KINDS.map((kind) => (
            <option key={kind.id} value={kind.id}>
              {t(kind.labelKey)}
            </option>
          ))}
        </select>
      </label>
      <Field label={t("plate.termsX")}>
        <SafeNumberInput value={input.m} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(m) => onChange({ m })} />
      </Field>
      <Field label={t("plate.termsY")}>
        <SafeNumberInput value={input.n} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(n) => onChange({ n })} />
      </Field>
      <AnsatzField input={input} onChange={onChange} />
      <div className="calc-note">
        {t("plate.terms.note", { max: MAX_RITZ_TERMS[input.ansatz] })}
        <Info about={t("plate.termsX")}>
          <p>{t("buckling.terms.hint", { max: MAX_RITZ_TERMS[input.ansatz] })}</p>
          <p>{t("plates.ansatz.info")}</p>
          <p>{t("buckling.boundary.hint")}</p>
        </Info>
      </div>
    </>
  );
}

/** Which functions the deflection is made of. */
export function AnsatzField({
  input,
  onChange,
}: {
  input: Pick<PlateBasics, "ansatz" | "m" | "n">;
  onChange: (patch: Pick<PlateBasics, "ansatz" | "m" | "n">) => void;
}) {
  const t = useT();
  const [lowered, setLowered] = useState<Ansatz | null>(null);
  const choose = (ansatz: Ansatz) => {
    const next = withAnsatz(ansatz, input);
    setLowered(next.m < input.m || next.n < input.n ? ansatz : null);
    onChange(next);
  };
  return (
    <label className="full">
      {t("plates.ansatz")}
      <select value={input.ansatz} onChange={(e) => choose(e.target.value as Ansatz)}>
        <option value="legendre">{t("plates.ansatz.legendre")}</option>
        <option value="beam">{t("plates.ansatz.beam")}</option>
      </select>
      {lowered === input.ansatz && (
        <span className="field-note" role="status">
          {t("plates.ansatz.lowered", { max: MAX_RITZ_TERMS[lowered] })}
        </span>
      )}
    </label>
  );
}
