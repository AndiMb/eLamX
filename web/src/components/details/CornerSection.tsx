import { useAtom } from "jotai";
import { formatSignificant } from "../../lib/numberFormat";
import { cornerDetail } from "../../store/detailAtoms";
import { springInInputFamily } from "../../store/springInAtoms";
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
import { SafeNumberInput } from "../SafeNumberInput";

/** Tension across the plies of the corner when a moment bends it open. */
export function CornerSection({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const [input, setInput] = useAtom(springInInputFamily(laminateId));
  const { data: result, thrown } = useDetail(cornerDetail, laminateId);
  const series: XYSeries[] = result ? [{ label: "σr", color: 0, points: result.radii.map((r, i) => [r, result.stresses[i]] as const) }] : [];

  return (
    <Fold title={t("corner.title")} used={Boolean(input.opening_moment)}>
      <div className="calc-fields">
        <Field label={t("field.opening_moment")}>
          <SafeNumberInput optional
            unit="Nmm/mm"
            signed
            value={input.opening_moment || null}
            onChange={(moment) => setInput(({ opening_moment: _before, ...rest }) => (moment ? { ...rest, opening_moment: moment } : rest))}
          />
        </Field>
        <Explained about={t("page.inputs")} items={[[t("field.opening_moment"), t("corner.moment.tip")]]}>
          {t("corner.geometry")}
        </Explained>
      </div>
      {thrown && <Failure thrown={thrown} />}
      {result && (
        <>
          <ResultValues>
            <ResultValue
              label={<Label text={t("corner.maximum")} />}
              note={
                result.radius !== null && result.layer_number !== null
                  ? t("corner.where", { radius: formatSignificant(result.radius, 4, locale), nr: result.layer_number })
                  : undefined
              }
            >
              <QuantityDisplay category="stress" value={result.maximum} />
            </ResultValue>
            {result.reserve_factor !== null && (
              <ResultValue label={t("notch.reserve")}>
                <ReserveValue value={result.reserve_factor} />
              </ResultValue>
            )}
          </ResultValues>
          <Notes notes={result.notes} />
          <XYChart
            series={series}
            marks={result.radius === null ? [] : [{ axis: "x", value: result.radius }]}
            xLabel={t("corner.chart.radius")}
            yLabel="σr [MPa]"
            title={t("corner.chart")}
            name="eckenaufreissen"
            data={() => curveTable(t("corner.chart"), t("corner.chart.radius"), series)}
          />
        </>
      )}
    </Fold>
  );
}
