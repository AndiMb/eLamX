import { useState } from "react";
import { atom, useAtom, useAtomValue } from "jotai";
import { ChartScatter, FlaskConical } from "lucide-react";
import type { CouponInput } from "../../lib/generated/CouponInput";
import type { CouponResult } from "../../lib/generated/CouponResult";
import { detailError, errorText, isIncomplete } from "../../lib/details/messages";
import type { RawData } from "../../lib/generated/RawData";
import { formatSignificant, NO_VALUE } from "../../lib/numberFormat";
import { elamx } from "../../lib/wasm";
import { couponDetail, couponInputFamily } from "../../store/detailAtoms";
import { useDetailT, type DetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { CalculationPage, ResultValue, ResultValues } from "../CalculationPage";
import { ModuleRawData } from "../ModuleRawData";
import { Panel } from "../Panel";
import { ProjectModuleHeader } from "../ProjectModuleHeader";
import { ResultLine } from "../ResultLine";
import { TableActions } from "../TableActions";
import { useAnalysisName } from "../useAnalysisName";
import { Explained, Failure, Field, Notes, FieldText, FieldArea } from "./common";
import { TakeOverDialog } from "./TakeOverDialog";
import { XYChart } from "./XYChart";
import { useDetail } from "./useDetail";

const UNITS = ["MPa", "GPa", "ksi", "psi"];

/** The three strengths a series gives, with the factor k they come from. */
function strengths(result: CouponResult) {
  return [
    { basis: "mean", k: null, value: result.mean },
    { basis: "b", k: result.k_b, value: result.b_basis },
    { basis: "a", k: result.k_a, value: result.a_basis },
  ] as const;
}

function strengthTable(result: CouponResult, unit: string, t: DetailT) {
  return {
    title: t("tests.out.title"),
    columns: [
      { key: "basis", label: t("tests.out.basis") },
      { key: "k", label: "k" },
      { key: "strength", label: `${t("tests.out.strength")} [${unit}]` },
    ],
    rows: strengths(result).map((s) => [t(`tests.out.basis.${s.basis}`), s.k, s.value]),
  };
}

const requestAtom = atom((get) => get(couponDetail.request("")));

export function TestEvaluationContent() {
  const t = useDetailT();
  const locale = useLocale();
  const name = useAnalysisName("testEvaluation");
  const [input, setInput] = useAtom(couponInputFamily(""));
  const request = useAtomValue(requestAtom);
  const { data: result, thrown, stale } = useDetail(couponDetail, "");
  const [taking, setTaking] = useState(false);
  const set = (patch: Partial<CouponInput>) => setInput((current) => ({ ...current, ...patch }));
  const number = (value: number) => formatSignificant(value, 4, locale);
  const { unit } = input;
  const failed = thrown !== null && !isIncomplete(detailError(thrown)) ? errorText(detailError(thrown), { t, locale }) : null;

  return (
    <>
      <ProjectModuleHeader
        kind="testEvaluation"
        summary={
          failed ? (
            <ResultLine tone="fails" verdict={t("results.none")} detail={failed} scope={t("tests.scope")} />
          ) : (
            result && (
              <ResultLine
                tone={result.b_basis === null ? "unknown" : "neutral"}
                icon={ChartScatter}
                verdict={t(result.b_basis === null ? "tests.noBasis" : "tests.out.basis.b")}
                values={
                  result.b_basis !== null && (
                    <span className="result-value">
                      <strong>{number(result.b_basis)}</strong> {unit}
                    </span>
                  )
                }
                detail={t("tests.detail", { mean: `${number(result.mean)} ${unit}`, cv: number(100 * result.cv), count: result.values.length })}
                scope={t("tests.scope")}
                stale={stale}
              />
            )
          )
        }
      />
      <ModuleRawData
        kind="testEvaluation"
        request={request}
        load={() => ({
          promise: elamx.compute_raw("compute_coupon_test", request!).then((json) => JSON.parse(json) as RawData),
          cancel: () => {},
        })}
      />
      <CalculationPage>
        <section className="panel module-input">
          <div className="calc-fields">
            <Field label={t("tests.in.values")} className="full">
              <FieldArea
                className="details-values"
                value={input.values}
                spellCheck={false}
                placeholder={t("tests.placeholder")}
                onChange={(e) => set({ values: e.target.value })}
              />
            </Field>
            <Field label={t("tests.in.unit")}>
              <FieldText list="coupon-units" value={unit} onChange={(e) => set({ unit: e.target.value })} />
            </Field>
            <datalist id="coupon-units">
              {UNITS.map((u) => (
                <option key={u} value={u} />
              ))}
            </datalist>
            <label className="checkbox">
              <input type="checkbox" checked={input.modified_cv} onChange={(e) => set({ modified_cv: e.target.checked })} /> {t("tests.in.modified")}
            </label>
            <Explained
              about={t("page.inputs")}
              items={[
                [t("tests.in.values"), t("tests.in.values.tip")],
                [t("tests.in.unit"), t("tests.in.unit.tip")],
                [t("tests.in.modified"), t("tests.in.modified.tip")],
              ]}
            >
              {t("tests.about")}
            </Explained>
          </div>
        </section>

        <div className="module-results">
          {request === null && <p className="hint details-incomplete">{t("tests.empty")}</p>}
          {thrown && request !== null && <Failure thrown={thrown} />}
          {result && request !== null && (
            <Panel title={t("tests.out.title")} tools={<TableActions table={() => strengthTable(result, unit, t)} name="versuchsreihe" />}>
              <div className="details-pair">
                <div>
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>{t("tests.out.basis")}</th>
                        <th className="num">k</th>
                        <th className="num">
                          {t("tests.out.strength")}
                          <br />
                          <small>{unit}</small>
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {strengths(result).map((s) => (
                        <tr key={s.basis}>
                          <td>{t(`tests.out.basis.${s.basis}`)}</td>
                          <td className="num">{s.k === null ? "" : number(s.k)}</td>
                          <td className="num">{s.value === null ? NO_VALUE : number(s.value)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  <div className="details-actions">
                    <button type="button" onClick={() => setTaking(true)}>
                      <FlaskConical size={16} aria-hidden="true" /> {t("tests.couponTestTopComponent.takeover")}
                    </button>
                  </div>
                </div>
                <ResultValues>
                  <ResultValue label={t("tests.out.count")}>{result.values.length}</ResultValue>
                  <ResultValue label={t("tests.out.deviation")}>
                    {number(result.deviation)} {unit}
                  </ResultValue>
                  <ResultValue label={t("tests.out.cv")}>{number(100 * result.cv)} %</ResultValue>
                  {result.used_cv !== result.cv && <ResultValue label={t("tests.out.usedcv")}>{number(100 * result.used_cv)} %</ResultValue>}
                  <ResultValue label={t("tests.out.osl")} note={t("tests.out.osl.tip")}>
                    {result.significance === null
                      ? t("tests.out.osl.none")
                      : t(result.significance >= 0.05 ? "tests.out.osl.yes" : "tests.out.osl.no", { value: formatSignificant(result.significance, 2, locale) })}
                  </ResultValue>
                </ResultValues>
              </div>
              <Notes notes={result.notes} />
              <XYChart
                series={[{ label: t("tests.chart.values"), color: 0, dots: true, points: result.values.map((v, i) => [i + 1, v] as const) }]}
                marks={strengths(result).flatMap((s, i) =>
                  s.value === null ? [] : [{ axis: "y" as const, value: s.value, label: t(`tests.takeOver.basis.${s.basis}`), color: i === 0 ? undefined : i }],
                )}
                xLabel={t("tests.chart.specimen")}
                yLabel={t("tests.chart.strength", { value: unit })}
                title={t("tests.chart.values")}
                name="versuchsreihe"
                zero="none"
                tightX={false}
                data={() => ({
                  title: t("tests.chart.values"),
                  columns: [
                    { key: "nr", label: t("tests.chart.specimen"), decimals: 0 },
                    { key: "value", label: t("tests.chart.strength", { value: unit }) },
                  ],
                  rows: result.values.map((v, i) => [i + 1, v]),
                })}
              />
            </Panel>
          )}
          {taking && <TakeOverDialog input={input} testName={name} onClose={() => setTaking(false)} />}
        </div>
      </CalculationPage>
    </>
  );
}
