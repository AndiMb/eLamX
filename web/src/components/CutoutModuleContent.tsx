import { useState } from "react";
import { NotchSection } from "./details/NotchSection";
import { useAtom, useAtomValue } from "jotai";
import { cutoutFormula, howProps } from "../lib/formulas";
import { cutoutErrorFamily, cutoutInputFamily, loadableCutoutFamily } from "../store/cutoutAtoms";
import {
  CUTOUT_SHAPES,
  MAX_CUTOUT_TERMS,
  type CutoutGeometryDto,
  type CutoutInputDto,
  type CutoutShapeId,
} from "../lib/types";
import { CUTOUT_QUANTITIES, cutoutExtremes, peakOf, type CutoutQuantity } from "../lib/cutoutExtremes";
import { cutoutEdgeTable } from "../lib/tables/charts";
import { CalculationPage, ResultValue, ResultValues } from "./CalculationPage";
import { Info } from "./Info";
import { LoadFlowFields } from "./LoadFlowFields";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { SafeNumberInput } from "./SafeNumberInput";
import { Sym } from "./Sym";
import { Tabs } from "./Tabs";
import { CutoutEdgeChart } from "./charts/CutoutEdgeChart";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { formatSignificant, NO_VALUE } from "../lib/numberFormat";
import { Panel } from "./Panel";
import { TableActions } from "./TableActions";
import { useLocale, useT, type MessageKey } from "../i18n";

// What a hole does to the load path.
//
// A closed-form elasticity solution, not a mesh: Lekhnitskii's complex
// potentials evaluated exactly on the hole edge. The question it answers is
// the one a drawing raises - the load has to go round this hole, so how much
// worse does it get at the edge? For an isotropic sheet the answer is the
// textbook three; for a unidirectional carbon ply it is seven, and that
// difference is the reason the module is worth having.

function withShape(current: CutoutGeometryDto, shape: CutoutShapeId): CutoutGeometryDto {
  // Dimensions are carried across a shape change rather than reset: switching
  // between a square and a rectangle to see what the second side costs is the
  // everyday use, and retyping the first one each time would be noise.
  const a = current.a;
  const b = "b" in current ? current.b : a;
  const terms = "terms" in current ? current.terms : 11;
  switch (shape) {
    case "circular":
      return { shape, a };
    case "elliptical":
      return { shape, a, b };
    case "square":
      return { shape, a, terms };
    case "rectangular":
      return { shape, a, b, terms };
  }
}

export function CutoutModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(cutoutInputFamily(laminateId));
  const error = useAtomValue(cutoutErrorFamily(laminateId));
  const state = useAtomValue(loadableCutoutFamily(laminateId));
  const result = state.state === "hasData" ? state.data : null;
  const [quantity, setQuantity] = useState<CutoutQuantity>("n_theta");
  const [view, setView] = useState<"chart" | "table">("chart");
  const spec = CUTOUT_QUANTITIES.find((q) => q.id === quantity)!;
  const extremes = result && cutoutExtremes(result.points, quantity);
  // A resultant that is exactly zero at an angle comes back as noise, set to
  // the zero it is against the largest value in its own column.
  const text = (value: number | null, key: CutoutQuantity) => {
    if (value === null || !result) return NO_VALUE;
    const scale = Math.max(0, ...result.points.map((p) => Math.abs(p[key])).filter(Number.isFinite));
    return formatSignificant(Math.abs(value) < EDGE_NOISE * scale ? 0 : value, 5, locale);
  };

  const update = <K extends keyof CutoutInputDto>(key: K, value: CutoutInputDto[K]) => {
    setInput((current) => ({ ...current, [key]: value }));
  };
  const updateGeometry = (patch: Partial<Record<"a" | "b" | "terms", number>>) => {
    setInput((current) => ({ ...current, geometry: { ...current.geometry, ...patch } }));
  };
  const labels = SIZE_LABELS[input.geometry.shape];

  return (
    <CalculationPage>
      <section className="panel module-input">
        <div className="calc-fields">
          <label className="full">
            {t("strength.cutout.shape")}
            <select
              value={input.geometry.shape}
              onChange={(e) => update("geometry", withShape(input.geometry, e.target.value as CutoutShapeId))}
            >
              {CUTOUT_SHAPES.map((s) => (
                <option key={s.id} value={s.id}>
                  {t(s.labelKey)}
                </option>
              ))}
            </select>
          </label>
          <Field label={t(labels[0])}>
            <Quantity category="thickness" value={input.geometry.a} onChange={(v) => updateGeometry({ a: v })} />
          </Field>
          {"b" in input.geometry && (
            <Field label={t(labels[1])}>
              <Quantity category="thickness" value={input.geometry.b} onChange={(v) => updateGeometry({ b: v })} />
            </Field>
          )}
          {"terms" in input.geometry && (
            <Field label={t("cutout.terms")}>
              <SafeNumberInput
                value={input.geometry.terms}
                min={2}
                max={MAX_CUTOUT_TERMS}
                integer
                onChange={(terms) => updateGeometry({ terms })}
              />
            </Field>
          )}
          <div className="calc-note">
            {t("strength.cutout.sizeNote")}
            <Info about={t("strength.cutout.about")}>
              <p>{t("cutout.intro")}</p>
              <p>{t(`cutout.shape.hint.${input.geometry.shape}`)}</p>
            </Info>
          </div>
          <LoadFlowFields values={input} onChange={(field, value) => update(field, value)} />
          <Field className="full" label={t("strength.cutout.accuracy")}>
            <SafeNumberInput
              value={input.values}
              min={5}
              max={3601}
              integer
              onChange={(v) => update("values", v)}
            />
          </Field>
          <div className="calc-note">
            {t("cutout.loads")}
            <Info about={t("cutout.loads")}>
              <p>{t("cutout.loads.hint")}</p>
              <p>{t("cutout.values.hint")}</p>
            </Info>
          </div>
        </div>
      </section>

      <div className="module-results">
        {error && <p className="error">{t("cutout.error", { message: error })}</p>}
        {state.state === "loading" && <p className="hint">{t("results.computing")}</p>}

        {result && (
          <Panel
            title={
              <>
                {t("strength.cutout.title")}
                <Info about={t("strength.cutout.title")}>
                  <p>{t("cutout.chart.hint")}</p>
                </Info>
              </>
            }
            // Every point, not the thinned rows the screen lists.
            tools={<TableActions table={() => cutoutEdgeTable(result.points, t)} name="ausschnitt-rand" />}
          >
            <label className="calc-stage-field">
              {t("strength.cutout.quantity")}
              <select value={quantity} onChange={(e) => setQuantity(e.target.value as CutoutQuantity)}>
                {CUTOUT_QUANTITIES.map((q) => (
                  <option key={q.id} value={q.id}>
                    {q.id === "n_theta"
                      ? `${t("strength.cutout.alongForce")} [${q.unit}]`
                      : q.id === "m_theta"
                        ? `${t("strength.cutout.alongMoment")} [${q.unit}]`
                        : `${q.base}_${q.sub} [${q.unit}]`}
                  </option>
                ))}
              </select>
            </label>
            <ResultValues>
              {(["min", "max"] as const).map((which) => (
                <ResultValue
                  key={which}
                  label={
                    <>
                      <Sym base={spec.base} sub={spec.sub} /> {t(`strength.cutout.${which}`)}
                    </>
                  }
                  note={
                    extremes &&
                    t("strength.cutout.peakAt", { angle: formatSignificant(extremes[which].alpha, 4, locale) })
                  }
                >
                  {text(extremes ? extremes[which].value : null, quantity)} {spec.unit}
                </ResultValue>
              ))}
            </ResultValues>

            <Tabs
              label={t("strength.cutout.views")}
              tabs={(["chart", "table"] as const).map((id) => ({ id, label: t(`strength.cutout.view.${id}`) }))}
              value={view}
              onChange={setView}
            />
            {view === "chart" ? (
              <CutoutEdgeChart points={result.points} quantity={quantity} peakAlpha={extremes && peakOf(extremes).alpha} />
            ) : (
              <>
                <div className="calc-wide">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th className="num">α [°]</th>
                        {CUTOUT_QUANTITIES.map((q) => (
                          <th className="num" key={q.id}>
                            <Sym base={q.base} sub={q.sub} />
                            <small>{q.unit}</small>
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {everySoOften(result.points).map((point) => (
                        <tr key={point.alpha}>
                          <td className="num">{formatSignificant(point.alpha, 4, locale)}</td>
                          {CUTOUT_QUANTITIES.map((q) => (
                            <td className="num" key={q.id}>
                              {text(point[q.id], q.id)}
                            </td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <p className="hint">{t("strength.cutout.table.hint", { total: result.points.length })}</p>
              </>
            )}

            {result.peak_n_theta !== null && (
              <HowWasThisComputed {...howProps(cutoutFormula(result.peak_n_theta, { t, locale }))}>
                <p className="hint">{t("cutout.how.hint")}</p>
              </HowWasThisComputed>
            )}
          </Panel>
        )}
        <NotchSection laminateId={laminateId} />
      </div>
    </CalculationPage>
  );
}

/** What the mapping of the edge leaves of a zero, as a fraction of the column's
 *  largest value: 1e-7 at a circle under n_x = 1. */
const EDGE_NOISE = 1e-6;

/** What the two sizes are, in eLamX's words: the full size of the hole, which
 *  its notch strength takes them for. The edge stresses do not depend on it. */
const SIZE_LABELS = {
  circular: ["strength.cutout.diameter", "strength.cutout.diameter"],
  elliptical: ["strength.cutout.lengthX", "strength.cutout.lengthY"],
  square: ["strength.cutout.length", "strength.cutout.length"],
  rectangular: ["strength.cutout.length", "strength.cutout.depth"],
} as const satisfies Record<CutoutShapeId, readonly [MessageKey, MessageKey]>;

/**
 * Every fifteen degrees, whatever the sample count.
 *
 * The full 721 points are what the curve is drawn from and what the peak is
 * found in; a table of 721 rows is not something anyone reads. Twenty-four
 * rows are, and the chart above carries the rest.
 */
function everySoOften<T>(points: T[]): T[] {
  const wanted = 24;
  const step = Math.max(1, Math.floor((points.length - 1) / wanted));
  return points.filter((_, i) => i % step === 0);
}
