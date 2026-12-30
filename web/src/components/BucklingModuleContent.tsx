import { Link } from "react-router-dom";
import { bucklingFormula, howProps } from "../lib/formulas";
import { useState } from "react";
import { useAtom, useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import {
  bucklingErrorFamily,
  bucklingInputFamily,
  bucklingModeListFamily,
  bucklingSummaryFamily,
  selectedBucklingModeFamily,
} from "../store/bucklingAtoms";
import {
  BOUNDARY_CONDITIONS,
  D_MATRIX_KINDS,
  MAX_RITZ_TERMS,
  type BoundaryConditionId,
  type BucklingInputDto,
  type DMatrixKindId,
} from "../lib/types";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { SafeNumberInput } from "./SafeNumberInput";
import { Info } from "./Info";
import { Tabs } from "./Tabs";
import { Sym } from "./Sym";
import { BucklingShapeView } from "./charts/BucklingShapeView";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { PlateCheckList } from "./PlateCheckList";
import { StiffenerPanel } from "./StiffenerPanel";
import { AnsatzField } from "./PlateSupportFields";
import { BucklingAccuracy } from "./BucklingAccuracy";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { formatFixed, formatSignificantBeside } from "../lib/numberFormat";
import { Panel } from "./Panel";
import { useLocale, useT } from "../i18n";
import { bucklingModesTable } from "../lib/tables";
import { TableActions } from "./TableActions";

// The content behind the "buckling" entry in MODULE_REGISTRY: stability of a
// rectangular plate cut from this laminate, under in-plane load flows.
//
// The applied load flows are a DIRECTION, not a magnitude - the result is the
// factor they have to be scaled by to buckle the plate. That is why the
// defaults are -1/0/0 (unit compression in x) rather than a realistic load:
// with a unit load the factor and the critical load flow read the same, which
// is the least confusing starting point.
export function BucklingModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(bucklingInputFamily(laminateId));
  const summary = useAtomValue(bucklingSummaryFamily(laminateId));
  const modes = useAtomValue(bucklingModeListFamily(laminateId));
  const error = useAtomValue(bucklingErrorFamily(laminateId));
  const [tab, setTab] = useState<"general" | "stiffener">("general");
  const [selectedMode, setSelectedMode] = useAtom(selectedBucklingModeFamily(laminateId));
  // The list shortens when the term count drops, so the stored index can fall
  // past its end - see selectedBucklingModeFamily on why it is not reset.
  const activeMode = modes ? Math.min(selectedMode, modes.length - 1) : 0;
  // eLamX 3.x runs these before it computes at all; here they run on every
  // keystroke, so a blocking one has to hide the core's own message rather
  // than stand beside it - "not positive definite" is the same fact told
  // worse.
  const checks = plateChecks(input);
  const blocked = hasBlockingCheck(checks);

  const update = <K extends keyof BucklingInputDto>(key: K, value: BucklingInputDto[K]) => {
    setInput((c) => ({ ...c, [key]: value }));
  };

  return (
    <>
      {/* Input left and standing, results right and scrolling, from 1024 px
          up - see .module-split in App.css. */}
      <div className="module-split">
      <section className="panel module-input">
        <Tabs
          label={t("buckling.input.title")}
          tabs={[
            { id: "general", label: t("plate.tab.general") },
            {
              id: "stiffener",
              label: input.stiffeners.length > 0 ? `${t("plate.tab.stiffener")} (${input.stiffeners.length})` : t("plate.tab.stiffener"),
            },
          ]}
          value={tab}
          onChange={setTab}
        />
        {tab === "stiffener" ? (
          <StiffenerPanel
            stiffeners={input.stiffeners}
            onChange={(stiffeners) => update("stiffeners", stiffeners)}
            length={input.length}
            width={input.width}
            carry={{ value: input.stiffeners_carry_load, onChange: (value) => update("stiffeners_carry_load", value) }}
          />
        ) : (
          <div className="plate-fields">
            <Field label={t("plate.length")}>
              <Quantity category="thickness" value={input.length} onChange={(v) => update("length", v)} />
            </Field>
            <Field label={t("plate.width")}>
              <Quantity category="thickness" value={input.width} onChange={(v) => update("width", v)} />
            </Field>
            {(
              [
                ["n_x", "x"],
                ["n_y", "y"],
                ["n_xy", "xy"],
              ] as const
            ).map(([key, sub]) => (
              <Field key={key} className="third" label={<><Sym base="n" sub={sub} /> [N/mm]</>}>
                <SafeNumberInput value={input[key]} signed onChange={(v) => update(key, v)} />
              </Field>
            ))}
            <div className="plate-note">
              {t("plate.loads.note")}
              <Info about={t("buckling.loads")}>
                <p>{t("buckling.intro")}</p>
                <p>{t("buckling.loads.hint")}</p>
              </Info>
            </div>
            {(["bc_x", "bc_y"] as const).map((key) => (
              <label key={key}>
                {t(key === "bc_x" ? "plate.bcX" : "plate.bcY")}
                <select value={input[key]} onChange={(e) => update(key, e.target.value as BoundaryConditionId)}>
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
              <select value={input.d_matrix} onChange={(e) => update("d_matrix", e.target.value as DMatrixKindId)}>
                {D_MATRIX_KINDS.map((k) => (
                  <option key={k.id} value={k.id}>
                    {t(k.labelKey)}
                  </option>
                ))}
              </select>
            </label>
            <Field label={t("plate.termsX")}>
              <SafeNumberInput value={input.m} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(v) => update("m", v)} />
            </Field>
            <Field label={t("plate.termsY")}>
              <SafeNumberInput value={input.n} min={1} max={MAX_RITZ_TERMS[input.ansatz]} integer onChange={(v) => update("n", v)} />
            </Field>
            <AnsatzField input={input} onChange={(patch) => setInput((c) => ({ ...c, ...patch }))} />
            <div className="plate-note">
              {t("plate.terms.note", { max: MAX_RITZ_TERMS[input.ansatz] })}
              <Info about={t("plate.termsX")}>
                <p>{t("buckling.terms.hint", { max: MAX_RITZ_TERMS[input.ansatz] })}</p>
                <p>{t("plates.ansatz.info")}</p>
                <p>{t("buckling.boundary.hint")}</p>
              </Info>
            </div>
          </div>
        )}
      </section>

      <div className="module-results">
      <PlateCheckList checks={checks} severity="error" />
      {error && !blocked && <p className="error">{t("buckling.error", { message: error })}</p>}

      {summary && (
        <>
          <PlateCheckList checks={checks} severity="warning" />
          {summary.symmetryWarning && (
            <p className="warning">
              <TriangleAlert size={14} /> {t("buckling.symmetryWarning")}{" "}
              <Link to={`/laminates/${laminateId}`}>{t("buckling.symmetryWarning.link")}</Link>
            </p>
          )}
          {summary.criticalFactor == null && <p className="hint">{t("buckling.noBuckling")}</p>}
          <BucklingAccuracy laminateId={laminateId} criticalFactor={summary.criticalFactor ?? null} />
        </>
      )}

      {summary?.criticalFactor != null && (
        <Panel
          title={t("buckling.modes.title")}
          tools={
            modes &&
            modes.length > 1 && (
              <TableActions
                table={() => bucklingModesTable(modes.map((m) => m.eigenvalue), t)}
                name="beuleigenwerte"
              />
            )
          }
        >
          <div className="grid shape-and-list">
            <BucklingShapeView laminateId={laminateId} />
            {modes && modes.length > 1 && (
              <div className="chart">
                <p className="chart-title">{t("buckling.modes.list")}</p>
                {/* Rows double as a mode picker, so the table and the 3D
                    view's dropdown drive the same selection. */}
                <table className="chart-table selectable-rows">
                  <thead>
                    <tr>
                      <th>{t("buckling.modes.column.nr")}</th>
                      <th>{t("buckling.loadFactor")}</th>
                      <th>{t("buckling.modes.column.ratio")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {modes.map((mode, i) => (
                      <tr
                        key={mode.index}
                        className={i === activeMode ? "selected" : undefined}
                        aria-selected={i === activeMode}
                        onClick={() => setSelectedMode(i)}
                      >
                        <td>{i + 1}</td>
                        <td>{formatSignificantBeside(mode.eigenvalue, 1, 5, locale)}</td>
                        <td>{formatFixed(mode.eigenvalue / modes[0].eigenvalue, 2, locale)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <p className="hint">{t("buckling.modes.list.hint")}</p>
              </div>
            )}
          </div>
          <HowWasThisComputed
            {...howProps(bucklingFormula(summary.criticalFactor, { m: input.m, n: input.n }, { t, locale }))}
          >
            <p className="hint">{t("buckling.how.hint", { m: input.m, n: input.n })}</p>
          </HowWasThisComputed>
        </Panel>
      )}
      </div>
      </div>
    </>
  );
}
