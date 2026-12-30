import { useMemo, useState } from "react";
import { pressureVesselFormula, howProps } from "../lib/formulas";
import { useAtom, useAtomValue } from "jotai";
import {
  loadablePressureVesselFamily,
  pressureVesselErrorFamily,
  pressureVesselInputFamily,
  pressureVesselLayersFamily,
  pressureVesselSummaryFamily,
} from "../store/pressureVesselAtoms";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { materialsByIdAtom } from "../store/knownReservesAtoms";
import { knownReserves } from "../lib/knownReserves";
import { RADIUS_TYPES, type PressureVesselInputDto, type RadiusTypeId } from "../lib/types";
import { formatSignificant } from "../lib/numberFormat";
import { useQuantityFormat } from "../lib/quantityFormat";
import { CalculationPage, ResultValue, ResultValues } from "./CalculationPage";
import { Info } from "./Info";
import { PlyStateTable } from "./PlyStateTable";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { Sym } from "./Sym";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { Panel } from "./Panel";
import { TubeSection } from "./details/TubeSection";
import { isTube } from "../lib/isTube";
import { useLocale, useT } from "../i18n";

// The content behind the "pressureVessel" entry in MODULE_REGISTRY: a
// thin-walled cylinder wound from this laminate.
//
// Two things make it a module of its own rather than a CLT load case. The load
// is not given but derived - the boiler formula on the mean radius, hoop twice
// axial - and the wall is held straight rather than moment-free, so the
// analysis reports the moments that constraint takes. On top of that the hoop
// strain follows 1/r through the wall, which is the one place a vessel is not
// a flat laminate.
export function PressureVesselModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(pressureVesselInputFamily(laminateId));
  const summary = useAtomValue(pressureVesselSummaryFamily(laminateId));
  const layers = useAtomValue(pressureVesselLayersFamily(laminateId));
  const error = useAtomValue(pressureVesselErrorFamily(laminateId));
  const loadableState = useAtomValue(loadablePressureVesselFamily(laminateId));

  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);
  const known = useMemo(() => layers && plies && knownReserves(layers, plies, materials), [layers, plies, materials]);
  const lengthFormat = useQuantityFormat("thickness");

  // Geometry the vessel's own numbers say nothing about, kept local: they
  // scale a strain into a displacement and belong to the question being asked,
  // not to the laminate.
  const [length, setLength] = useState(1000);
  const [diameter, setDiameter] = useState(400);

  const update = <K extends keyof PressureVesselInputDto>(
    key: K,
    value: PressureVesselInputDto[K],
  ) => setInput((c) => ({ ...c, [key]: value }));

  const missing = known?.missing ?? [];
  // A tube has results of its own: those for the pressure alone would
  // contradict them.
  const tube = isTube(input);

  return (
    <CalculationPage>
      <section className="panel module-input">
        <div className="calc-fields">
          <Field label={t("parts.vessel.radius")}>
            <Quantity category="thickness" value={input.radius} onChange={(v) => update("radius", v)} />
          </Field>
          <label>
            {t("parts.vessel.radiusType")}
            <select value={input.radius_type} onChange={(e) => update("radius_type", e.target.value as RadiusTypeId)}>
              {RADIUS_TYPES.map((type) => (
                <option key={type.id} value={type.id}>
                  {t(type.labelKey)}
                </option>
              ))}
            </select>
          </label>
          <Field label={t("parts.vessel.pressure")}>
            <Quantity category="stress" value={input.pressure} signed onChange={(v) => update("pressure", v)} />
          </Field>
          <div className="calc-note">
            {t("vessel.pressure")}
            <Info about={t("parts.vessel.input")}>
              <p>{t("vessel.intro")}</p>
              <p>{t("vessel.radiusType.hint")}</p>
            </Info>
          </div>
          {!tube && (
            <>
              <Field label={t("parts.vessel.length")}>
                <Quantity category="thickness" value={length} onChange={setLength} />
              </Field>
              <Field label={t("parts.vessel.diameter")}>
                <Quantity category="thickness" value={diameter} onChange={setDiameter} />
              </Field>
              <div className="calc-note">{t("parts.vessel.sizeNote")}</div>
            </>
          )}
        </div>
      </section>

      <div className="module-results">
        {error && <p className="error">{t("vessel.error", { message: error })}</p>}
        {loadableState.state === "loading" && <p className="hint">{t("results.computing")}</p>}

        {summary && !tube && (
          <Panel title={t("parts.vessel.result")}>
            <ResultValues>
              <ResultValue label={<Sym base="ε" sub={t("parts.vessel.axialSub")} />}>
                {formatSignificant(summary.axialStrain, 4, locale)}
              </ResultValue>
              <ResultValue label={<Sym base="ε" sub={t("parts.vessel.radialSub")} />}>
                {formatSignificant(summary.hoopStrain, 4, locale)}
              </ResultValue>
              <ResultValue label={t("parts.vessel.deltaLength")}>
                {lengthFormat.compact(summary.axialStrain * length)} {lengthFormat.unit}
              </ResultValue>
              <ResultValue label={t("parts.vessel.deltaDiameter")}>
                {lengthFormat.compact(summary.hoopStrain * diameter)} {lengthFormat.unit}
              </ResultValue>
              <ResultValue
                label={
                  <>
                    <Sym base="n" sub="x" /> ({t("vessel.axial")})
                  </>
                }
              >
                {formatSignificant(summary.axialFlow, 4, locale)} N/mm
              </ResultValue>
              <ResultValue
                label={
                  <>
                    <Sym base="n" sub="y" /> ({t("vessel.hoop")})
                  </>
                }
              >
                {formatSignificant(summary.hoopFlow, 4, locale)} N/mm
              </ResultValue>
            </ResultValues>
            <HowWasThisComputed {...howProps(pressureVesselFormula(summary.meanRadius, { t, locale }))}>
              <p className="hint">{t("vessel.how.hint")}</p>
            </HowWasThisComputed>
          </Panel>
        )}

        {!tube && known && plies && known.layers.length > 0 && (
          <Panel title={t("parts.plies")}>
            {missing.length > 0 && (
              <p className="hint">
                {t("verdict.missingStrengths", { names: missing.map((id) => materials[id]?.name ?? "?").join(", ") })}
              </p>
            )}
            <PlyStateTable layers={known.layers} plies={plies} name="druckbehaelter-lagen" />
            <p className="hint">{t("parts.plies.hint")}</p>
          </Panel>
        )}
        <TubeSection laminateId={laminateId} />
      </div>
    </CalculationPage>
  );
}
