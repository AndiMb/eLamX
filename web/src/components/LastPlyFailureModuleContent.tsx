import { Symbols } from "./Symbols";
import { useState, type ReactNode } from "react";
import { lastPlyFailureFormula, howProps } from "../lib/formulas";
import { useAtom, useAtomValue } from "jotai";
import { ChevronLeft, ChevronRight, TriangleAlert } from "lucide-react";
import {
  lastPlyFailureErrorFamily,
  lastPlyFailureInputFamily,
  lastPlyFailurePathFamily,
  lastPlyFailurePliesFamily,
  lastPlyFailureSummaryFamily,
  loadableLastPlyFailureFamily,
} from "../store/lastPlyFailureAtoms";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { lpfMissingStrengths, lpfUnloaded } from "../lib/lpfVerdict";
import { criterionName, type FailureType, type LastPlyFailureInputDto } from "../lib/types";
import { FailureSequenceChart } from "./charts/FailureSequenceChart";
import { CalculationPage, ResultValue, ResultValues } from "./CalculationPage";
import { Expert } from "./Expert";
import { Info } from "./Info";
import { LoadFlowFields } from "./LoadFlowFields";
import { PlyStateTable } from "./PlyStateTable";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { QuantityDisplay } from "./QuantityDisplay";
import { ReserveValue } from "./ReserveValue";
import { SafeNumberInput } from "./SafeNumberInput";
import { Sym } from "./Sym";
import { Tabs } from "./Tabs";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { formatReserve, NO_VALUE } from "../lib/numberFormat";
import { Panel } from "./Panel";
import { LevelsIgnored, ShearIgnored } from "./ShearIgnored";
import { TableActions } from "./TableActions";
import { failureModeLabel, useLocale, useT, type MessageKey } from "../i18n";
import { lpfPathTable } from "../lib/tables";

const FAILURE_TYPE_KEYS: Record<FailureType, MessageKey> = {
  FiberFailure: "lpf.type.ff",
  MatrixFailure: "lpf.type.iff",
  GeneralMaterialFailure: "lpf.type.gmf",
  Undamaged: "lpf.type.none",
};

const VIEWS = ["sequence", "path", "plies"] as const;
type View = (typeof VIEWS)[number];

// The content behind the "lastPlyFailure" entry in MODULE_REGISTRY: how far
// past its first failed ply the laminate carries the load.
//
// Unlike the layer-by-layer analysis, the load here is a magnitude AND a
// direction: every reserve factor reported is a multiple of exactly this load,
// and the degradation path depends on which ply fails first, so scaling the
// load does not simply scale the answer once several plies have failed.
export function LastPlyFailureModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(lastPlyFailureInputFamily(laminateId));
  const summary = useAtomValue(lastPlyFailureSummaryFamily(laminateId));
  const path = useAtomValue(lastPlyFailurePathFamily(laminateId));
  const error = useAtomValue(lastPlyFailureErrorFamily(laminateId));
  const loadableState = useAtomValue(loadableLastPlyFailureFamily(laminateId));

  const update = <K extends keyof LastPlyFailureInputDto>(
    key: K,
    value: LastPlyFailureInputDto[K],
  ) => setInput((c) => ({ ...c, [key]: value }));

  const setLoad = (field: keyof LastPlyFailureInputDto["loads"], value: number) =>
    setInput((c) => ({ ...c, loads: { ...c.loads, [field]: value } }));

  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const iterationPlies = useAtomValue(lastPlyFailurePliesFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);
  const [view, setView] = useState<View>("sequence");
  const [selected, setSelected] = useState(0);
  // The path shortens when the input changes.
  const iteration = path ? Math.min(selected, path.length - 1) : 0;
  const response = loadableState.state === "hasData" ? loadableState.data : null;
  const missing = response && plies ? lpfMissingStrengths(response.iterations, plies, materials) : [];
  const unloaded = lpfUnloaded(input);

  const open = (index: number) => {
    setSelected(index);
    setView("plies");
  };

  const factor = (label: ReactNode, event: { reserve_factor: number } | null) => (
    <ResultValue label={label}>
      {event ? <QuantityDisplay category="reserveFactor" value={event.reserve_factor} /> : NO_VALUE}
    </ResultValue>
  );

  return (
    <CalculationPage>
      <section className="panel module-input">
        <div className="calc-fields">
          <LoadFlowFields
            values={input.loads}
            onChange={setLoad}
          />
          <Field label="ΔT">
            <Quantity category="temperatureDelta" signed value={input.loads.delta_t} onChange={(v) => setLoad("delta_t", v)} />
          </Field>
          <Field label="Δc">
            <Quantity category="percent" signed value={input.loads.delta_h} onChange={(v) => setLoad("delta_h", v)} />
          </Field>
          <div className="calc-note">
            {t("strength.lpf.loadNote")}
            <Info about={t("lpf.loads")}>
              <p>{t("lpf.intro")}</p>
              <p>{t("lpf.loads.hint")}</p>
            </Info>
          </div>
          <Expert title={t("strength.lpf.expert")}>
            <Field label={<Sym base="j" sub="A" />}>
              <SafeNumberInput value={input.j_a} onChange={(v) => update("j_a", v)} />
            </Field>
            <Field label={t("strength.lpf.degradationFactor")}>
              <SafeNumberInput value={input.degradation_factor} onChange={(v) => update("degradation_factor", v)} />
            </Field>
            <Field label={<Sym base="ε" sub={t("strength.lpf.epsAllow")} />}>
              <Quantity category="strain" value={input.epsilon_crit} onChange={(v) => update("epsilon_crit", v)} />
            </Field>
            <label className="calc-check">
              <input
                type="checkbox"
                checked={input.degrade_all_on_fibre_failure}
                onChange={(e) => update("degrade_all_on_fibre_failure", e.target.checked)}
              />
              {t("strength.lpf.degradeAll")}
            </label>
            <label className="calc-check">
              <input
                type="checkbox"
                checked={Boolean(input.keep_hygrothermal_constant)}
                onChange={(e) => update("keep_hygrothermal_constant", e.target.checked)}
              />
              {t("strength.keep")}
            </label>
            <div className="calc-note">{t("strength.keep.info")}</div>
            <div className="calc-note">
              {t("lpf.degradation")}
              <Info about={t("lpf.degradation")}>
                <p><Symbols>{t("strength.lpf.degradationInfo")}</Symbols></p>
              </Info>
            </div>
          </Expert>
        </div>
      </section>

      <div className="module-results">
        <ShearIgnored laminateId={laminateId} />
        <LevelsIgnored laminateId={laminateId} />
        {error && <p className="error">{t("lpf.error", { message: error })}</p>}
        {loadableState.state === "loading" && <p className="hint">{t("results.computing")}</p>}
        {unloaded && !error && <p className="hint">{t("strength.lpf.unloaded")}</p>}
        {missing.length > 0 && !unloaded && (
          <p className="warning">
            <TriangleAlert size={14} />{" "}
            {t("verdict.missingStrengths", { names: missing.map((id) => materials[id]?.name ?? "?").join(", ") })}
          </p>
        )}

        {summary && path && path.length > 0 && missing.length === 0 && !unloaded && (
          <Panel
            title={t("strength.lpf.result")}
            tools={<TableActions table={() => lpfPathTable(path, t, locale)} name="lpf-pfad" />}
          >
            <ResultValues>
              {factor(t("lpf.rfIff"), summary.firstMatrixFailure)}
              {factor(t("lpf.rfFf"), summary.firstFibreFailure)}
              {factor(<Symbols>{t("strength.lpf.epsRf")}</Symbols>, summary.firstEpsilon)}
              {factor(t("lpf.efLpf"), summary.exceedanceFactor)}
            </ResultValues>

            {summary.fibreBeforeMatrixFailure && (
              <p className="warning">
                <TriangleAlert size={14} /> {t("lpf.fibreBeforeMatrix")}
              </p>
            )}

            <Tabs
              label={t("strength.lpf.views")}
              tabs={VIEWS.map((id) => ({ id, label: t(`strength.lpf.view.${id}`) }))}
              value={view}
              onChange={setView}
            />
            {view === "sequence" && <FailureSequenceChart laminateId={laminateId} />}
            {view === "path" && (
              <>
                <p className="hint">
                  {t("strength.lpf.path.hint")}
                  {" "}
                  {t("lpf.path.hint")}
                </p>
                <div className="calc-scroll">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>{t("strength.lpf.iteration")}</th>
                        <th>{t("lpf.path.column.layer")}</th>
                        <th className="num">RF</th>
                        <th>{t("lpf.path.column.type")}</th>
                        <th className="wide-only">{t("lpf.path.column.mode")}</th>
                        <th className="wide-only">{t("lpf.path.column.criterion")}</th>
                        <th className="wide-only">{t("lpf.path.column.damage")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {path.map((row) => (
                        <tr key={row.index} className="selectable" onClick={() => open(row.index)}>
                          <td>
                            <button type="button" className="ply-open">
                              {row.index + 1}
                            </button>
                          </td>
                          <td>{row.layerNumber}</td>
                          <td className="num">
                            <ReserveValue value={row.reserveFactor} />
                          </td>
                          {/* "Undamaged" is a real outcome here: under a load no
                              criterion reacts to, nothing is degraded. */}
                          <td>
                            <span className={`chip${row.failureType === "FiberFailure" ? " danger" : ""}`}>
                              {t(FAILURE_TYPE_KEYS[row.failureType])}
                            </span>
                          </td>
                          <td className="wide-only">{failureModeLabel(locale, row.failureName) || NO_VALUE}</td>
                          <td className="wide-only">{criterionName(row.criterionId, t)}</td>
                          <td className="wide-only">
                            {t("lpf.path.damage", {
                              iff: row.matrixFailedCount,
                              ff: row.fibreFailedCount,
                              total: row.plyCount,
                            })}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </>
            )}
            {view === "plies" && iterationPlies && plies && (
              <>
                <PlyStateTable layers={iterationPlies[iteration]} plies={plies} name={`lpf-iteration-${iteration + 1}`}>
                  <button
                    type="button"
                    className="icon-button"
                    disabled={iteration === 0}
                    onClick={() => setSelected(iteration - 1)}
                    aria-label={t("strength.lpf.previous")}
                    title={t("strength.lpf.previous")}
                  >
                    <ChevronLeft size={16} />
                  </button>
                  <select
                    aria-label={t("strength.lpf.iteration")}
                    value={iteration}
                    onChange={(e) => setSelected(Number(e.target.value))}
                  >
                    {path.map((row) => (
                      <option key={row.index} value={row.index}>
                        {t("strength.lpf.iterationOption", {
                          nr: row.index + 1,
                          ply: row.layerNumber,
                          rf: formatReserve(row.reserveFactor, { decimals: 3, notation: "fixed" }, locale),
                        })}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="icon-button"
                    disabled={iteration === path.length - 1}
                    onClick={() => setSelected(iteration + 1)}
                    aria-label={t("strength.lpf.next")}
                    title={t("strength.lpf.next")}
                  >
                    <ChevronRight size={16} />
                  </button>
                </PlyStateTable>
                <p className="hint">{t("strength.lpf.plies.hint")}</p>
              </>
            )}

            <HowWasThisComputed
              {...howProps(lastPlyFailureFormula(input.degradation_factor, summary.steps, { t, locale }))}
            >
              <p className="hint">{t("lpf.how.hint", { steps: summary.steps })}</p>
            </HowWasThisComputed>
          </Panel>
        )}
      </div>
    </CalculationPage>
  );
}
