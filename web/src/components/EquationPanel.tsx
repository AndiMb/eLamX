import { useAtomValue, useSetAtom } from "jotai";
import { TriangleAlert } from "lucide-react";
import { materialsAtom } from "../store/materialsAtoms";
import {
  activeLoadCaseFamily,
  laminateConfigFamily,
  updateActiveLoadCaseAtom,
  type LoadCase,
} from "../store/laminateAtoms";
import { solvedLoadsFamily, solvedStrainsFamily } from "../store/derivedAtoms";
import { DOF_NAMES, HYGROTHERMAL_FIELDS, LOAD_FIELDS, STRAIN_FIELDS } from "../lib/constants";
import { BREAKPOINTS } from "../lib/breakpoints";
import { Info } from "./Info";
import { CheckLine } from "./CheckLine";
import { MobileCollapse } from "./MobileCollapse";
import { FieldScope } from "./Field";
import { SafeNumberInput } from "./SafeNumberInput";
import { Quantity } from "./Quantity";
import { AbdMatrixPanel } from "./AbdMatrixPanel";
import { symText, type SymbolSpec } from "../lib/symbols";
import { Sym } from "./Sym";
import { formatNumber, formatScientific, isFiniteResult, matrixScale, NO_VALUE, withoutNoise } from "../lib/numberFormat";
import { useLocale, useT } from "../i18n";

// Where the blocks stop fitting in a row the loads alone stay open: the page
// is loads and answer then, and what lies between them a tap away.
const EQUATION_QUERY = BREAKPOINTS.equation.condition;

/** A prescribed load or strain: a click on its symbol leads to the field. */
function Prescribed({ symbol, value, onChange }: { symbol: SymbolSpec; value: number; onChange: (value: number) => void }) {
  return (
    <FieldScope>
      {(id) => (
        <>
          <label className="equation-label" htmlFor={id}><Sym {...symbol} /></label>
          <SafeNumberInput value={value} aria-label={symText(symbol)} signed onChange={onChange} />
        </>
      )}
    </FieldScope>
  );
}

// Mirrors the classic CLT equation's spatial layout, as in the Java
// original's CalculationPanel:
//
//     {n;m}_mech + {n;m}_hygrotherm = [ABD] * {eps;kappa}
//
// Replaces the old DOF-input table + the separate "Geloeste Lasten"/"Geloeste
// Verzerrungen" panels, which together used to repeat the same 12 numbers
// across three disconnected places.
//
// dT/dH deliberately sit OUTSIDE the equation row: they are not operands of
// it. They are the state change from which the core derives the hygrothermal
// vector (via each layer's alpha/beta), so they belong above the equation as
// its parameters - putting them into the "+" slot, as an earlier version did,
// claimed a spot in the equation that the hygrothermal vector itself owns.
//
// Each of the 6 load rows and 6 strain rows has a FIXED identity (N_x stays
// N_x); only which side of a given DOF is editable vs computed toggles with
// config.useStrain[i]. Clicking a computed (read-only-styled) value flips
// that DOF's prescription - replacing the old, spatially disconnected
// "prescribe strain" checkbox column, which had no natural place to live once
// the loads and strains columns moved to opposite ends of the equation row.
/** Load flows have no unit setting, so no format setting either. */
const LOAD_FORMAT = { decimals: 3, notation: "fixed" } as const;

export function EquationPanel({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  // Every edit here goes into the ACTIVE load case, not into the laminate:
  // the laminate is the stack, a load case is one thing done to it.
  const config = useAtomValue(activeLoadCaseFamily(laminateId));
  const updateLoadCase = useSetAtom(updateActiveLoadCaseAtom);
  const loads = useAtomValue(solvedLoadsFamily(laminateId));
  const strains = useAtomValue(solvedStrainsFamily(laminateId));

  const strainScale = strains ? matrixScale([STRAIN_FIELDS.map((field) => strains[field])]) : 0;

  const setConfig = (update: (loadCase: LoadCase) => LoadCase) =>
    updateLoadCase({ laminateId, update });

  const updateDofValue = (index: number, value: number) => {
    setConfig((c) => ({ ...c, dofValues: c.dofValues.map((v, i) => (i === index ? value : v)) }));
  };

  const setPrescribed = (index: number, useStrain: boolean) => {
    setConfig((c) => ({ ...c, useStrain: c.useStrain.map((f, i) => (i === index ? useStrain : f)) }));
  };

  return (
    <section className="panel">
      <h2>
        {t("equation.title")}
        <Info about={t("equation.title")}>
          <p>{t("equation.prescribe.hint")}</p>
          <p>{t("equation.hygrothermalState.hint")}</p>
          <p>{t("equation.hygrothermalLoads.hint")}</p>
        </Info>
      </h2>

      <div className="equation-state">
        <span className="equation-state-title">{t("equation.hygrothermalState")}</span>
        <div className="equation-state-field">
          <FieldScope>
            {(id) => (
              <>
                <label className="equation-label" htmlFor={id}>&Delta;T</label>
                <Quantity
                  category="temperatureDelta"
                  aria-label="ΔT"
                  signed
                  value={config.deltaT}
                  onChange={(v) => setConfig((c) => ({ ...c, deltaT: v }))}
                />
              </>
            )}
          </FieldScope>
        </div>
        <div className="equation-state-field">
          <FieldScope>
            {(id) => (
              <>
                <label className="equation-label" htmlFor={id}>&Delta;c</label>
                <Quantity
                  category="percent"
                  aria-label="Δc"
                  signed
                  value={config.deltaH}
                  onChange={(v) => setConfig((c) => ({ ...c, deltaH: v }))}
                />
              </>
            )}
          </FieldScope>
        </div>
        <NoEffect laminateId={laminateId} deltaT={config.deltaT} deltaH={config.deltaH} />
        <CheckLine
          label={t("strength.keep")}
          checked={Boolean(config.keepHygrothermalConstant)}
          onChange={(keepHygrothermalConstant) => setConfig((c) => ({ ...c, keepHygrothermalConstant }))}
        >
          <p>{t("strength.keep.info")}</p>
        </CheckLine>
      </div>

      <div className="equation-row">
        <div className="equation-block">
          <h3 title={t("equation.loads")}>
            {t("equation.loads")} <small>{t("equation.loads.units")}</small>
          </h3>
          {/* Keeps the six value rows level with the ABD matrix's body rows,
              which sit one row lower because of its column-index header. */}
          <div className="equation-head-spacer" aria-hidden="true" />
          <div className="equation-cells">
          {DOF_NAMES.map((names, i) => {
            const editable = !config.useStrain[i];
            return (
              <div className="equation-cell" key={symText(names.load)}>
                {!editable && <span className="equation-label"><Sym {...names.load} /></span>}
                {editable ? (
                  <Prescribed symbol={names.load} value={config.dofValues[i]} onChange={(v) => updateDofValue(i, v)} />
                ) : (
                  <button
                    type="button"
                    className="equation-computed"
                    onClick={() => setPrescribed(i, false)}
                    aria-label={t("equation.prescribe", { name: symText(names.load) })}
                    title={t("equation.prescribe.title", { name: symText(names.load) })}
                  >
                    {!loads ? "…" : formatNumber(loads[LOAD_FIELDS[i]], LOAD_FORMAT, locale)}
                  </button>
                )}
              </div>
            );
          })}
          </div>
        </div>

        {/* On a phone the equation metaphor is already gone - the row stacks
            into a linear form, and the ABD matrix has to scroll sideways. What
            is left of it there is the two things a phone is for: the load
            column and the strain column. The middle - the operators, the
            derived hygrothermal loads and the matrix - goes behind one tap. */}
        <MobileCollapse title={t("equation.middle")} below={EQUATION_QUERY}>
          <span className="equation-op">+</span>

          {/* Purely derived - unlike the load/strain columns there is nothing
              to prescribe here, so these are plain read-only values rather
              than the clickable .equation-computed buttons. */}
          <div className="equation-block">
          <h3>{t("equation.hygrothermalLoads")}</h3>
          <div className="equation-head-spacer" aria-hidden="true" />
          <div className="equation-cells">
          {DOF_NAMES.map((names, i) => (
            <div className="equation-cell" key={symText(names.load)}>
              <span className="equation-label"><Sym {...names.load} /></span>
              <span className="equation-derived">
                {!loads
                  ? "…"
                  : isFiniteResult(loads[HYGROTHERMAL_FIELDS[i]])
                    ? formatNumber(loads[HYGROTHERMAL_FIELDS[i]], LOAD_FORMAT, locale)
                    : NO_VALUE}
              </span>
            </div>
            ))}
          </div>
          </div>

          <span className="equation-op">=</span>

          <div className="equation-block equation-abd">
            <AbdMatrixPanel laminateId={laminateId} />
          </div>

          <span className="equation-op">&times;</span>
        </MobileCollapse>

        {/* Output, unless a degree of freedom is prescribed as a strain - and
            then it is the input, so the collapse steps aside. Six read-only
            rows are about 380 px on a phone, which is most of the distance
            between a load and the verdict below. */}
        <MobileCollapse
          title={t("equation.strains")}
          below={EQUATION_QUERY}
          disabled={config.useStrain.some(Boolean)}
        >
        <div className="equation-block">
          <h3>{t("equation.strains")}</h3>
          <div className="equation-head-spacer" aria-hidden="true" />
          <div className="equation-cells equation-cells-last">
          {DOF_NAMES.map((names, i) => {
            const editable = config.useStrain[i];
            return (
              <div className="equation-cell" key={symText(names.strain)}>
                {!editable && <span className="equation-label"><Sym {...names.strain} /></span>}
                {editable ? (
                  <Prescribed symbol={names.strain} value={config.dofValues[i]} onChange={(v) => updateDofValue(i, v)} />
                ) : (
                  <button
                    type="button"
                    className="equation-computed"
                    onClick={() => setPrescribed(i, true)}
                    aria-label={t("equation.prescribe", { name: symText(names.strain) })}
                    title={t("equation.prescribe.title", { name: symText(names.strain) })}
                  >
                    {!strains
                      ? "…"
                      : isFiniteResult(strains[STRAIN_FIELDS[i]])
                        ? formatScientific(withoutNoise(strains[STRAIN_FIELDS[i]], strainScale), 4, locale)
                        : NO_VALUE}
                  </button>
                )}
              </div>
            );
          })}
          </div>
        </div>
        </MobileCollapse>
      </div>
    </section>
  );
}

/** A change of temperature on materials that do not expand gives the result of
 *  no change at all, which looks like a result. */
function NoEffect({ laminateId, deltaT, deltaH }: { laminateId: string; deltaT: number; deltaH: number }) {
  const t = useT();
  const { layers } = useAtomValue(laminateConfigFamily(laminateId));
  const materials = useAtomValue(materialsAtom).filter((m) => layers.some((l) => l.materialId === m.id));
  if (materials.length === 0) return null;
  const messages = [
    deltaT !== 0 && materials.every((m) => m.alpha_t_par === 0 && m.alpha_t_nor === 0) ? t("hygrothermal.noExpansion") : null,
    deltaH !== 0 && materials.every((m) => m.beta_par === 0 && m.beta_nor === 0) ? t("hygrothermal.noSwelling") : null,
  ].filter((message) => message !== null);
  return messages.map((message) => (
    <p key={message} className="warning" role="status">
      <TriangleAlert size={14} aria-hidden="true" /> {message}
    </p>
  ));
}
