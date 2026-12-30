import { useState } from "react";
import { useAtom, useStore } from "jotai";
import type { NotchInput } from "../../lib/generated/NotchInput";
import type { NotchMethod } from "../../lib/generated/NotchMethod";
import { formatSignificant } from "../../lib/numberFormat";
import { elamx } from "../../lib/wasm";
import { cutoutInputFamily } from "../../store/cutoutAtoms";
import { laminatesRequest, notchDetail } from "../../store/detailAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { ResultValue, ResultValues } from "../CalculationPage";
import { QuantityDisplay } from "../QuantityDisplay";
import { ReserveValue } from "../ReserveValue";
import { Explained, Failure, Field, Label, Notes } from "./common";
import { Fold } from "./Fold";
import { XYChart, type XYSeries } from "./XYChart";
import { curveTable } from "./results";
import { useDetail } from "./useDetail";
import { FieldSelect } from "../Field";
import { Quantity } from "../Quantity";

const EMPTY: NotchInput = { strength0: null, method: "psc", distance: null, width: null };

/** Strength of the plate with this hole, under the stresses at its edge. */
export function NotchSection({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const store = useStore();
  const [input, setInput] = useAtom(cutoutInputFamily(laminateId));
  const { data: result, thrown } = useDetail(notchDetail, laminateId);
  // Belongs to the button beside it, not to the file.
  const [measured, setMeasured] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const notch = input.notch ?? EMPTY;

  const set = (patch: Partial<NotchInput>) => {
    setError(null);
    setInput(({ notch: before, ...rest }) => {
      const next = { ...(before ?? EMPTY), ...patch };
      const empty = next.strength0 === null && next.distance === null && next.width === null;
      return empty ? rest : { ...rest, notch: next };
    });
  };
  const ask = async (call: (request: string) => Promise<string>, extra: object, take: (value: number) => Partial<NotchInput>) => {
    const { laminate, materials } = laminatesRequest(store.get, laminateId);
    try {
      set(take(JSON.parse(await call(JSON.stringify({ laminate, materials, ...extra }))) as number));
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    }
  };

  const series: XYSeries[] = result ? [{ label: "σ/σ∞", color: 0, points: result.positions.map((x, i) => [x, result.stresses[i]] as const) }] : [];
  const distanceName = notch.method === "psc" ? "d_0" : "a_0";

  return (
    <Fold title={t("notch.title")} used={input.notch !== undefined}>
      <div className="calc-fields">
        <Field label={t("notch.method")}>
          <FieldSelect value={notch.method} onChange={(e) => set({ method: e.target.value as NotchMethod, distance: null })}>
            <option value="psc">{t("notch.method.psc")}</option>
            <option value="asc">{t("notch.method.asc")}</option>
          </FieldSelect>
        </Field>
        <Field label={t("field.strength0")}>
          <Quantity optional category="stress" min={0} value={notch.strength0} onChange={(strength0) => set({ strength0 })} />
        </Field>
        <Field label={t("notch.distance", { name: distanceName })}>
          <Quantity optional category="thickness" min={0} value={notch.distance} onChange={(distance) => set({ distance })} />
        </Field>
        <Field label={t("field.width")}>
          <Quantity optional category="thickness" min={0} value={notch.width} onChange={(width) => set({ width })} />
        </Field>
        <Field label={t("field.measured")}>
          <Quantity optional category="stress" min={0} value={measured} onChange={setMeasured} />
        </Field>
        <Explained
          about={t("page.inputs")}
          items={[
            [t("field.strength0"), t("notch.strength0.tip")],
            [t("notch.distance", { name: distanceName }), t("notch.distance.tip")],
            [t("field.width"), t("notch.widthInput.tip")],
            [t("notch.firstPly"), t("notch.firstPly.tip")],
            [t("notch.calibrate"), t("notch.calibrate.tip")],
          ]}
        >
          <Label text={t("notch.empty")} />
        </Explained>
      </div>
      <div className="details-actions">
        <button
          type="button"
          onClick={() => void ask(elamx.compute_first_ply_failure_stress, { compression: input.n_x < 0 }, (strength0) => ({ strength0 }))}
        >
          {t("notch.firstPly")}
        </button>
        <button
          type="button"
          disabled={measured === null || notch.strength0 === null}
          onClick={() => void ask(elamx.calibrate_notch_distance, { input: { ...input, notch }, measured }, (distance) => ({ distance }))}
        >
          {t("notch.calibrate")}
        </button>
      </div>
      {error && <Failure thrown={error} />}
      {thrown && <Failure thrown={thrown} />}
      {result && (
        <>
          <ResultValues>
            {result.reserve_factor !== null && (
              <ResultValue label={t("notch.reserve")} note={<Label text={t("notch.reserve.tip")} />}>
                <ReserveValue value={result.reserve_factor} />
              </ResultValue>
            )}
            <ResultValue label={<Label text={t("notch.strength")} />} note={t("notch.strength.tip")}>
              <QuantityDisplay category="stress" value={result.strength} />
            </ResultValue>
            <ResultValue label={<Label text={t("notch.ratio")} />} note={t("notch.ratio.tip")}>
              {formatSignificant(result.ratio, 4, locale)}
            </ResultValue>
            <ResultValue label={<Label text={t("notch.kt")} />} note={t("notch.kt.tip")}>
              {formatSignificant(result.kt, 4, locale)}
            </ResultValue>
            <ResultValue label={t("notch.width")} note={t("notch.width.tip")}>
              {formatSignificant(result.width_factor, 4, locale)}
            </ResultValue>
            <ResultValue label={<Label text={distanceName} />}>
              <QuantityDisplay category="thickness" value={result.distance} />
            </ResultValue>
          </ResultValues>
          <Notes notes={result.notes} />
          <XYChart
            series={series}
            marks={[{ axis: "x", value: result.distance, label: distanceName.replace("_0", "₀") }]}
            xLabel={t("notch.chart.position")}
            yLabel="σ/σ∞"
            title={t("notch.chart")}
            name="kerbfestigkeit"
            data={() => curveTable(t("notch.chart"), t("notch.chart.position"), series)}
          />
        </>
      )}
    </Fold>
  );
}
