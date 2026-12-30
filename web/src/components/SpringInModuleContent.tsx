import { Link } from "react-router-dom";
import { springInFormula, howProps } from "../lib/formulas";
import { useAtom, useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import {
  loadableSpringInFamily,
  springInErrorFamily,
  springInInputFamily,
} from "../store/springInAtoms";
import { SPRING_IN_MODELS, type SpringInInputDto, type SpringInModelId } from "../lib/types";
import { Quantity } from "./Quantity";
import { SafeNumberInput } from "./SafeNumberInput";
import { CalculationPage, ResultValue, ResultValues } from "./CalculationPage";
import { Info } from "./Info";
import { Panel } from "./Panel";
import { Sym } from "./Sym";
import { SpringInOutlineView } from "./charts/SpringInOutlineView";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { formatSignificant } from "../lib/numberFormat";
import { CornerSection } from "./details/CornerSection";
import { useLocale, useT } from "../i18n";

// How far a corner cured from this laminate closes when it leaves the tool.
//
// The cheapest module in the program and one of the most useful: it is a
// closed-form expression, not a solve, and what it answers is a question that
// otherwise costs a trial part. A laminate shrinks far more through its
// thickness than along its fibres, and at a bend that difference goes into the
// angle - so the part comes off sharper than the tool it was cured on, and the
// tool has to be cut with a deliberate overbend to compensate.
//
// One number does the work: the laminate's own thermal expansion coefficient
// in the direction running around the bend, which the CLT already knows. The
// through-thickness one has to be typed in, because classical laminate theory
// is a plane stress theory and does not have it.

export function SpringInModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(springInInputFamily(laminateId));
  const error = useAtomValue(springInErrorFamily(laminateId));
  const state = useAtomValue(loadableSpringInFamily(laminateId));
  const result = state.state === "hasData" ? state.data : null;

  const update = <K extends keyof SpringInInputDto>(key: K, value: SpringInInputDto[K]) => {
    setInput((current) => ({ ...current, [key]: value }));
  };

  const setModel = (id: SpringInModelId) => {
    setInput((current) => ({
      ...current,
      // The shrinkage strains are kept while switching back and forth, so a
      // reader comparing the two models does not have to retype them.
      model:
        id === "enhanced_radford"
          ? {
              model: "enhanced_radford",
              eps_circumferential:
                current.model.model === "enhanced_radford" ? current.model.eps_circumferential : 0,
              eps_thickness:
                current.model.model === "enhanced_radford" ? current.model.eps_thickness : 0,
            }
          : { model: "simple_radford" },
      model_name:
        id === "enhanced_radford" ? "enhanced Radford Model" : "Simple Radford Model",
    }));
  };

  const setShrinkage = (key: "eps_circumferential" | "eps_thickness", value: number) => {
    setInput((current) =>
      current.model.model === "enhanced_radford"
        ? { ...current, model: { ...current.model, [key]: value } }
        : current,
    );
  };

  const enhanced = input.model.model === "enhanced_radford" ? input.model : null;

  return (
    <CalculationPage>
      <section className="panel module-input">
        <div className="calc-fields">
          <label className="full">
            {t("parts.springIn.model")}
            <select value={input.model.model} onChange={(e) => setModel(e.target.value as SpringInModelId)}>
              {SPRING_IN_MODELS.map((m) => (
                <option key={m.id} value={m.id}>
                  {t(m.labelKey)}
                </option>
              ))}
            </select>
          </label>
          <div className="calc-note">
            {t(`springIn.model.hint.${input.model.model}`)}
            <Info about={t("parts.springIn.model")}>
              <p>{t("springIn.intro")}</p>
              <p>{t("springIn.shrinkage.hint")}</p>
            </Info>
          </div>
          {enhanced && (
            <>
              <label>
                <span>
                  <Sym base="ε" sub={t("parts.springIn.shrinkSubR")} /> [–]
                </span>
                <SafeNumberInput
                  value={enhanced.eps_thickness}
                  signed
                  onChange={(v) => setShrinkage("eps_thickness", v)}
                />
              </label>
              <label>
                <span>
                  <Sym base="ε" sub={t("parts.springIn.shrinkSubU")} /> [–]
                </span>
                <SafeNumberInput
                  value={enhanced.eps_circumferential}
                  signed
                  onChange={(v) => setShrinkage("eps_circumferential", v)}
                />
              </label>
              <div className="calc-note">{t("parts.springIn.shrinkNote")}</div>
            </>
          )}
          <label>
            {t("parts.springIn.angle")}
            <Quantity category="angle" value={input.angle} onChange={(v) => update("angle", v)} />
          </label>
          <label>
            {t("parts.springIn.radius")}
            <Quantity category="thickness" value={input.radius} onChange={(v) => update("radius", v)} />
          </label>
          <label className="full">
            <span>
              <Sym base="α" sub={t("parts.springIn.thickSub")} />
            </span>
            <Quantity category="thermalExpansion" value={input.alphat_thick} signed onChange={(v) => update("alphat_thick", v)} />
          </label>
          <label>
            <span>
              <Sym base="T" sub={t("parts.springIn.baseSub")} />
            </span>
            <Quantity category="temperature" value={input.base_temp} signed onChange={(v) => update("base_temp", v)} />
          </label>
          <label>
            <span>
              <Sym base="T" sub={t("parts.springIn.cureSub")} />
            </span>
            <Quantity category="temperature" value={input.hardening_temp} signed onChange={(v) => update("hardening_temp", v)} />
          </label>
          <label className="full">
            {t("parts.springIn.circum")}
            <select
              value={input.zero_deg_as_circum_dir ? "0" : "90"}
              onChange={(e) => update("zero_deg_as_circum_dir", e.target.value === "0")}
            >
              <option value="0">{t("springIn.circumDirection.zero")}</option>
              <option value="90">{t("springIn.circumDirection.ninety")}</option>
            </select>
          </label>
          <div className="calc-note">
            {t("springIn.geometry")}
            <Info about={t("springIn.geometry")}>
              <p>{t("springIn.geometry.hint")}</p>
              <p>{t("springIn.alphaThick.hint")}</p>
            </Info>
          </div>
        </div>
      </section>

      <div className="module-results">
        {/* The module refuses for two reasons, and they are different kinds
            of problem: an unsymmetric stack is a laminate this model cannot
            describe, a radius under half the thickness is a typo. */}
        {error &&
          (error.includes("symmetric laminate") ? (
            <p className="warning">
              <TriangleAlert size={14} /> {t("springIn.needsSymmetric")}{" "}
              <Link to={`/laminates/${laminateId}`}>{t("buckling.symmetryWarning.link")}</Link>
            </p>
          ) : (
            <p className="error">{t("springIn.error", { message: error })}</p>
          ))}
        {state.state === "loading" && <p className="hint">{t("results.computing")}</p>}

        {result && (
          <Panel
            title={
              <>
                {t("parts.springIn.result")}
                <Info about={t("parts.springIn.result")}>
                  <p>{t("springIn.outline.hint")}</p>
                </Info>
              </>
            }
          >
            <ResultValues>
              <ResultValue
                label={t("parts.springIn.delta")}
                note={
                  enhanced &&
                  t("springIn.split", {
                    thermal: formatSignificant(result.thermal_angle, 4, locale),
                    chemical: formatSignificant(result.chemical_angle, 4, locale),
                  })
                }
              >
                {formatSignificant(result.delta_angle, 4, locale)}°
              </ResultValue>
              <ResultValue label={t("parts.springIn.angle")}>{formatSignificant(result.final_angle, 5, locale)}°</ResultValue>
              <ResultValue label={t("springIn.alphaCircum")}>
                {formatSignificant(result.alpha_circumferential * 1e6, 4, locale)} ppm/K
              </ResultValue>
            </ResultValues>

            <SpringInOutlineView
              angle={input.angle}
              radius={input.radius}
              thickness={result.thickness}
              deltaAngle={result.delta_angle}
            />

            <HowWasThisComputed {...howProps(springInFormula(result, { t, locale }))}>
              <p className="hint">
                {t("springIn.how.hint", {
                  alpha: formatSignificant(result.alpha_circumferential * 1e6, 4, locale),
                  deltaT: formatSignificant(result.delta_t, 4, locale),
                })}
              </p>
            </HowWasThisComputed>
          </Panel>
        )}
        <CornerSection laminateId={laminateId} />
      </div>
    </CalculationPage>
  );
}
