import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { deformationFormula, howProps } from "../lib/formulas";
import { useCallback, useMemo, useState } from "react";
import { Plus, TriangleAlert, X } from "lucide-react";
import { Link } from "react-router-dom";
import {
  addDeformationLoadAtom,
  deformationErrorFamily,
  deformationInputFamily,
  deformationSummaryFamily,
  loadableDeformationFamily,
  removeDeformationLoadAtom,
} from "../store/deformationAtoms";
import type { DeformationInputDto, NamedLoadDto } from "../lib/types";
import { formatSignificant } from "../lib/numberFormat";
import { hasTransverseLoad, isLargeDeflection } from "../lib/deflectionVerdict";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { SafeNumberInput } from "./SafeNumberInput";
import { CalculationPage, ResultValue, ResultValues } from "./CalculationPage";
import { Info } from "./Info";
import { Panel } from "./Panel";
import { PlateSizeFields, PlateSupportFields } from "./PlateSupportFields";
import { PlateTabs } from "./PlateTabs";
import { Sym } from "./Sym";
import { PlateView3D, type PlateViewLoad } from "./charts/PlateView3D";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { ShearIgnored } from "./ShearIgnored";
import { PlateCheckList } from "./PlateCheckList";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { plyGeometryOf } from "../lib/plateScene/plyGeometry";
import { scaleBounds } from "../lib/plateScene/scale";
import { plateFieldDefinition } from "../lib/plateFields";
import { PlateFieldControls } from "./charts/PlateFieldControls";
import { PlateLegend, type PlateLegendModel } from "./charts/PlateLegend";
import { anchorFraction, legendTicks } from "../lib/plateScene/legend";
import { useQuantityFormat } from "../lib/quantityFormat";
import {
  loadablePlateFieldFamily,
  loadablePlateGeometryFamily,
  plateFieldErrorFamily,
  plateViewFamily,
} from "../store/plateViewAtoms";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { knownReservesFamily, materialsByIdAtom } from "../store/knownReservesAtoms";
import { useLocale, useT } from "../i18n";

// The content behind the "deformation" entry in MODULE_REGISTRY: how far a
// rectangular plate of this laminate deflects under transverse load.
//
// The same Ritz series as the buckling module, with a load vector instead of a
// geometric stiffness matrix - which is why the 3D view is literally the same
// component. One difference matters for reading it: a buckling mode has a
// shape but no amplitude, a deflection has both, so the numbers under the
// picture are real millimetres.
export function DeformationModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(deformationInputFamily(laminateId));
  const summary = useAtomValue(deformationSummaryFamily(laminateId));
  const error = useAtomValue(deformationErrorFamily(laminateId));
  // Same guard rails as the buckling module - the plate and its edges are the
  // same input, and eLamX 3.x checks both modules with the same code.
  const checks = plateChecks(input);
  const blocked = hasBlockingCheck(checks);
  const loadableState = useAtomValue(loadableDeformationFamily(laminateId));
  // The 3D body is drawn as the laminate it is, so it needs the expanded
  // stack - thickness and where one ply ends and the next begins.
  const plies = plyGeometryOf(useAtomValue(layerContributionsFamily(laminateId)));
  const addLoad = useSetAtom(addDeformationLoadAtom);
  const removeLoad = useSetAtom(removeDeformationLoadAtom);
  // The list itself is the atom value, so this only changes when a load does -
  // which is exactly when the arrows in the picture should be rebuilt.
  const load = useMemo<PlateViewLoad>(
    () => ({ kind: "transverse", loads: input.loads }),
    [input.loads],
  );

  // The body and the colours on it are two calls on the same grid: the
  // geometry only changes with the plate, the field every time the reader
  // picks another quantity. Both keep their last value while the next one is
  // computed, so switching does not blank the picture.
  const [view, setView] = useAtom(plateViewFamily(laminateId));
  const [zScale, setZScale] = useState(0.15);
  const fieldError = useAtomValue(plateFieldErrorFamily(laminateId));
  const geometryState = useAtomValue(loadablePlateGeometryFamily(laminateId));
  const fieldState = useAtomValue(loadablePlateFieldFamily(laminateId));
  const geometry = geometryState.state === "hasData" ? geometryState.data : null;
  const shown = fieldState.state === "hasData" ? fieldState.data : null;

  // The deflection cannot carry holes - only a failure criterion refuses to
  // answer - so a null here would be a bug in the core, not a gap in the data.
  const body = useMemo(
    () => geometry?.result.values.map((row) => row.map((v) => v ?? 0)) ?? null,
    [geometry],
  );

  // Everything about the colours comes from the field that was actually
  // computed, not from the one the picker is on: while the next one is in
  // flight those two differ, and mixing them shows one quantity's numbers
  // under another's name.
  const shownField = shown ? plateFieldDefinition(shown.field) : null;

  // Without strengths the reserve is zero all over the plate, which the
  // colours would show as failure.
  const known = useAtomValue(knownReservesFamily(laminateId));
  const materials = useAtomValue(materialsByIdAtom);
  const contributions = useAtomValue(layerContributionsFamily(laminateId));
  const material = shown && contributions?.[shown.layer]?.material_id;
  const ply = shown && known?.layers[shown.layer];
  const unknownReserve =
    shown?.field === "ReserveFactor" &&
    !!material &&
    !!ply &&
    known.missing.includes(material) &&
    Number.isNaN(ply.rr_lower.minimal_reserve_factor);
  const fieldScale = shownField?.scale ?? "diverging";

  // The core counts plies from the top, the drawn bands from the bottom.
  const highlightBand =
    shown && shownField?.perPly
      ? plies.layerIndices.indexOf(shown.layer)
      : null;

  // Without values the view would paint the deflection in the reserve's
  // colours - green, that is. This is its neutral grey, without a legend.
  const blank = useMemo(() => shown?.result.values.map((row) => row.map(() => 0)), [shown]);

  // The displayed quantity decides the unit, so the marks and the readout are
  // formatted here rather than inside a view that does not know what it shows.
  const valueFormat = useQuantityFormat(shownField?.category ?? "thickness");
  const positionFormat = useQuantityFormat("thickness");

  const autoLimits = shown ? scaleBounds(fieldScale, shown.result.min, shown.result.max) : null;
  const limits = view.bounds === "auto" ? autoLimits : view.bounds;

  const markers = useMemo(
    () =>
      shown && !unknownReserve
        ? ([
            { at: shown.result.min_at, kind: "min", text: t("plate3d.extreme.min", { value: valueFormat.compact(shown.result.min) }) },
            { at: shown.result.max_at, kind: "max", text: t("plate3d.extreme.max", { value: valueFormat.compact(shown.result.max) }) },
          ] as const)
        : undefined,
    // valueFormat is rebuilt on every render; its identity is not the signal.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [shown, unknownReserve, t, locale],
  );

  // One model for the bar on screen and the one drawn into an exported image.
  const legendModel = useMemo<PlateLegendModel | null>(() => {
    if (!shown || !limits || !shownField || unknownReserve) return null;
    return {
      title: t(shownField.labelKey),
      unit: valueFormat.unit,
      ticks: legendTicks(limits).map(({ t: at, value }) => ({
        t: at,
        text: valueFormat.compact(value),
      })),
      anchor: anchorFraction(fieldScale, limits),
      range: `${valueFormat.compact(shown.result.min)} … ${valueFormat.compact(shown.result.max)}`,
      kind: fieldScale,
      gaps: shown.result.gaps,
    };
    // valueFormat is rebuilt on every render; its identity is not the signal.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shown, limits, shownField, unknownReserve, fieldScale, t, locale]);

  const readoutText = useCallback(
    ({ x, y, value }: { x: number; y: number; value: number | null }) => {
      const at = { x: positionFormat.text(x), y: positionFormat.text(y) };
      return value === null
        ? t("plate3d.readout.gap", at)
        : t("plate3d.readout", { ...at, value: valueFormat.compact(value) });
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [t, locale, shownField?.category],
  );

  const update = <K extends keyof DeformationInputDto>(key: K, value: DeformationInputDto[K]) =>
    setInput((c) => ({ ...c, [key]: value }));

  const updateLoad = (index: number, patch: Partial<NamedLoadDto>) =>
    setInput((c) => ({
      ...c,
      loads: c.loads.map((load, i) => (i === index ? ({ ...load, ...patch } as NamedLoadDto) : load)),
    }));

  const lengthFormat = useQuantityFormat("thickness");
  const reading = (value: number) => `${lengthFormat.compact(value)} ${lengthFormat.unit}`;
  const loaded = hasTransverseLoad(input);

  return (
    <CalculationPage>
      <PlateTabs
        label={t("deformation.input.title")}
        input={input}
        onStiffeners={(stiffeners) => update("stiffeners", stiffeners)}
      >
        <PlateSizeFields input={input} onChange={(patch) => setInput((c) => ({ ...c, ...patch }))} />

        <h3>
          {t("plates.loads")}
          <Info about={t("plates.loads")}>
            <p>{t("deformation.loads.hint")}</p>
            <p>{t("deformation.load.point.hint")}</p>
          </Info>
        </h3>
        {input.loads.map((load, index) => (
          <div className="calc-load" key={`${load.kind}-${index}`}>
            <div className="calc-load-head">
              {t(`plates.load.${load.kind}`)}
              <button
                type="button"
                className="icon-button"
                onClick={() => removeLoad({ laminateId, index })}
                title={t("deformation.load.remove")}
                aria-label={t("deformation.load.remove")}
              >
                <X size={14} />
              </button>
            </div>
            <div className="calc-fields">
              <label>
                {t("deformation.load.name")}
                <input type="text" value={load.name} onChange={(e) => updateLoad(index, { name: e.target.value })} />
              </label>
              <Field label={load.kind === "Surface" ? `${t("plates.load.pressure")} [MPa]` : `${t("plates.load.force")} [N]`}>
                <SafeNumberInput value={load.force} signed onChange={(v) => updateLoad(index, { force: v })} />
              </Field>
              {load.kind === "Point" &&
                (["x", "y"] as const).map((axis) => (
                  <Field key={axis} label={<>{t(`plates.load.${axis}`)} [mm]</>}>
                    <SafeNumberInput
                      value={load[axis]}
                      signed
                      onChange={(v) => updateLoad(index, { [axis]: v } as Partial<NamedLoadDto>)}
                    />
                  </Field>
                ))}
            </div>
          </div>
        ))}
        <div className="calc-buttons">
          <button type="button" onClick={() => addLoad({ laminateId, kind: "Surface" })}>
            <Plus size={14} /> {t("deformation.load.addSurface")}
          </button>
          <button type="button" onClick={() => addLoad({ laminateId, kind: "Point" })}>
            <Plus size={14} /> {t("plates.load.Point")}
          </button>
        </div>

        <PlateSupportFields input={input} onChange={(patch) => setInput((c) => ({ ...c, ...patch }))} />

        <Field label={t("plates.limit.label")}>
          <Quantity
            category="thickness"
            value={input.max_displacement_z}
            onChange={(v) => update("max_displacement_z", v)}
          />
        </Field>
        <div className="calc-note">
          {t("plates.limit.note")}
          <Info about={t("plates.limit.label")}>
            <p>{t("plates.limit.info")}</p>
          </Info>
        </div>
      </PlateTabs>

      <div className="module-results">
        <PlateCheckList checks={checks} severity="error" />
        {!loaded && <p className="hint">{t("plates.load.none")}</p>}
        {error && !blocked && loaded && <p className="error">{t("deformation.error", { message: error })}</p>}
        {loadableState.state === "loading" && <p className="hint">{t("results.computing")}</p>}

        {summary && !blocked && loaded && (
          <Panel
            title={
              <>
                {t("deformation.shape.title")}
                <Info about={t("plates.view")}>
                  <p>{t("deformation.intro")}</p>
                  <p>{t("buckling.plate3d.hint")}</p>
                </Info>
              </>
            }
          >
            {/* The whole analysis is linear: the plate's stiffness is taken at
                its undeformed shape. eLamX does not warn about it. */}
            {isLargeDeflection(input, Math.max(Math.abs(summary.maxDeflection), Math.abs(summary.minDeflection))) && (
              <p className="warning">
                <TriangleAlert size={14} /> {t("deformation.largeDeflection")}
              </p>
            )}
            <ShearIgnored laminateId={laminateId} />
            <PlateCheckList checks={checks} severity="warning" />
            {summary.symmetryWarning && (
              <p className="warning">
                <TriangleAlert size={14} /> {t("buckling.symmetryWarning")}{" "}
                <Link to={`/laminates/${laminateId}`}>{t("buckling.symmetryWarning.link")}</Link>
              </p>
            )}

            <ResultValues>
              <ResultValue label={<Sym base="w" sub="min" />}>{reading(summary.minDeflection)}</ResultValue>
              <ResultValue
                label={<Sym base="w" sub="max" />}
                note={t("plates.extremes.at", {
                  x: formatSignificant(summary.maxAt[0], 4, locale),
                  y: formatSignificant(summary.maxAt[1], 4, locale),
                })}
              >
                {reading(summary.maxDeflection)}
              </ResultValue>
            </ResultValues>

            {/* A field can fail on its own - a criterion without its
                parameters, say - while the deflection above it is fine. */}
            {fieldError && <p className="error">{t("deformation.error", { message: fieldError })}</p>}
            {unknownReserve && (
              <p className="hint">{t("verdict.missingStrengths", { names: materials[material]?.name ?? "?" })}</p>
            )}
            {body && body.length > 1 && (
              <>
                <PlateFieldControls laminateId={laminateId} currentBounds={autoLimits} />
                <label className="calc-stage-field">
                  {t("plates.zScale")}
                  <input
                    type="range"
                    min={0.02}
                    max={0.4}
                    step={0.01}
                    value={zScale}
                    onChange={(e) => setZScale(Number(e.target.value))}
                  />
                </label>
                {/* The same view as the buckling mode, on purpose: it is the
                    same Ritz field. The exaggeration is a fraction of the
                    shorter edge and is written into the picture. */}
                <div className="plate3d-with-legend viz">
                  <PlateView3D
                    surface={body}
                    length={input.length}
                    width={input.width}
                    thickness={plies.thickness}
                    plyBoundaries={plies.boundaries}
                    plyAngles={plies.angles}
                    highlightPly={highlightBand}
                    deflectionFraction={zScale}
                    values={unknownReserve ? blank : shown?.result.values}
                    bounds={unknownReserve ? [-1, 1] : (limits ?? undefined)}
                    scale={unknownReserve ? "diverging" : fieldScale}
                    bcX={input.bc_x}
                    bcY={input.bc_y}
                    load={load}
                    stiffeners={input.stiffeners}
                    markers={markers ? [...markers] : undefined}
                    legend={legendModel}
                    exportName={`${t(shownField?.labelKey ?? "plateField.deflection")}`}
                    readoutText={unknownReserve ? undefined : readoutText}
                    layers={view.visible}
                    onToggleLayer={(layer) =>
                      setView({
                        ...view,
                        visible: { ...view.visible, [layer]: !view.visible[layer] },
                      })
                    }
                    ariaLabel={t("plate3d.aria.deformation")}
                  />
                  {legendModel && <PlateLegend model={legendModel} />}
                </div>
              </>
            )}
            <HowWasThisComputed
              {...howProps(deformationFormula(summary.maxDeflection, { m: input.m, n: input.n }, { t, locale }))}
            >
              <p className="hint">{t("deformation.how.hint", { m: input.m, n: input.n })}</p>
            </HowWasThisComputed>
          </Panel>
        )}
      </div>
    </CalculationPage>
  );
}
