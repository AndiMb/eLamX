import { useState } from "react";
import { useAtom } from "jotai";
import type { BondedJointInput } from "../../lib/generated/BondedJointInput";
import type { BondedJointResult } from "../../lib/generated/BondedJointResult";
import type { LapType } from "../../lib/generated/LapType";
import { formatSignificant, NO_VALUE } from "../../lib/numberFormat";
import { bondedJointDetail, bondedJointInputFamily } from "../../store/detailAtoms";
import { useDetailT, type DetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { CalculationPage, ResultValue, ResultValues } from "../CalculationPage";
import { Panel } from "../Panel";
import { Quantity } from "../Quantity";
import { QuantityDisplay } from "../QuantityDisplay";
import { ReserveValue } from "../ReserveValue";
import { TableActions } from "../TableActions";
import { Tabs } from "../Tabs";
import { Explained, Failure, Field, Notes } from "./common";
import { LaminateSelect } from "./LaminateSelect";
import { XYChart, type XYSeries } from "./XYChart";
import { bondedChecks, curveTable } from "./results";
import { useDetail } from "./useDetail";
import { FieldSelect } from "../Field";
import { SafeNumberInput } from "../SafeNumberInput";

type Tab = "joint" | "adhesive";

function checkTable(result: BondedJointResult, t: DetailT) {
  return {
    title: t("joints.out.title"),
    columns: [
      { key: "check", label: t("joints.out.check") },
      { key: "maximum", label: t("joints.out.maximum"), category: "stress" as const },
      { key: "rf", label: t("joints.out.reserve"), category: "reserveFactor" as const },
    ],
    rows: bondedChecks(result, t).map((c) => [c.name, c.maximum, c.reserve]),
  };
}

export function BondedJointContent({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const [input, setInput] = useAtom(bondedJointInputFamily(laminateId));
  const { data: result, thrown, loading } = useDetail(bondedJointDetail, laminateId);
  const [tab, setTab] = useState<Tab>("joint");
  const set = (patch: Partial<BondedJointInput>) => setInput((current) => ({ ...current, ...patch }));
  const single = input.joint_type === "single";

  const series: XYSeries[] = result
    ? [
        { label: t("joints.chart.shear"), color: 0, points: result.positions.map((x, i) => [x, result.shear[i]] as const) },
        ...(result.peel ? [{ label: t("joints.chart.peel"), color: 1, points: result.positions.map((x, i) => [x, result.peel![i]] as const) }] : []),
      ]
    : [];

  return (
    <CalculationPage>
      <section className="panel module-input">
        <Tabs
          label={t("joints.bondedJointModuleData.name")}
          value={tab}
          onChange={setTab}
          tabs={(["joint", "adhesive"] as const).map((id) => ({ id, label: t(`joints.in.tab.${id}`) }))}
        />
        {tab === "joint" ? (
          <div className="calc-fields">
            <Field label={t("joints.in.type")} className="full">
              <FieldSelect value={input.joint_type} onChange={(e) => set({ joint_type: e.target.value as LapType })}>
                <option value="single">{t("joints.in.type.single")}</option>
                <option value="double">{t("joints.in.type.double")}</option>
              </FieldSelect>
            </Field>
            {!single && (
              <LaminateSelect
                label={t("joints.in.laps")}
                className="full"
                own={laminateId}
                value={input.partner}
                onChange={(partner) => set({ partner })}
              />
            )}
            <Field label={t("joints.in.load")}>
              <SafeNumberInput optional unit="N/mm" signed value={input.load} onChange={(load) => set({ load })} />
            </Field>
            <Field label={t("joints.in.overlap")}>
              <Quantity category="thickness" min={0} value={input.overlap} onChange={(overlap) => set({ overlap })} />
            </Field>
            <Field label={t("joints.in.bond.thickness")}>
              <Quantity category="thickness" min={0} value={input.bond_thickness} onChange={(bond_thickness) => set({ bond_thickness })} />
            </Field>
            <Explained
              about={t("page.inputs")}
              items={[
                [t("joints.in.type"), t("joints.in.type.tip")],
                [t("joints.in.load"), t("joints.in.load.tip")],
                [t("joints.in.laps"), t("joints.in.laps.tip")],
              ]}
            />
          </div>
        ) : (
          <div className="calc-fields">
            {single && (
              <Field label={t("joints.in.adhesive.e")}>
                <Quantity optional category="stiffness" min={0} value={input.adhesive_e} onChange={(adhesive_e) => set({ adhesive_e })} />
              </Field>
            )}
            <Field label={t("joints.in.adhesive.g")}>
              <Quantity optional category="stiffness" min={0} value={input.adhesive_g} onChange={(adhesive_g) => set({ adhesive_g })} />
            </Field>
            <Field label={t("joints.in.allow.shear")}>
              <Quantity optional category="stress" min={0} value={input.allow_shear} onChange={(allow_shear) => set({ allow_shear })} />
            </Field>
            {single && (
              <Field label={t("joints.in.allow.peel")}>
                <Quantity optional category="stress" min={0} value={input.allow_peel} onChange={(allow_peel) => set({ allow_peel })} />
              </Field>
            )}
            <Explained
              about={t("page.inputs")}
              items={[
                [t("joints.in.adhesive.e"), t("joints.in.adhesive.e.tip")],
                [t("joints.in.adhesive.g"), t("joints.in.adhesive.g.tip")],
              ]}
            />
          </div>
        )}
      </section>

      <div className="module-results">
        {thrown && <Failure thrown={thrown} />}
        {loading && <p className="hint">{t("results.computing")}</p>}
        {result && (
          <>
            <Panel title={t("joints.out.title")} tools={<TableActions table={() => checkTable(result, t)} name="klebverbindung" />}>
              <div className="calc-wide">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>{t("joints.out.check")}</th>
                      <th className="num">{t("joints.out.maximum")}</th>
                      <th className="num">{t("joints.out.reserve")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {bondedChecks(result, t).map(({ name, maximum, reserve }) => {
                      const failing = reserve !== null && reserve < 1;
                      return (
                        <tr key={name} className={failing ? "failed" : undefined}>
                          <td>{name}</td>
                          <td className="num">
                            <QuantityDisplay category="stress" value={maximum} />
                          </td>
                          <td className={failing ? "num failing" : "num"}>{reserve === null ? NO_VALUE : <ReserveValue value={reserve} />}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              <ResultValues>
                <ResultValue label={t("joints.out.mean")}>
                  <QuantityDisplay category="stress" value={result.mean_shear} />
                </ResultValue>
                {result.moment_factor !== null && (
                  <ResultValue label={t("joints.out.factor")} note={t("joints.out.factor.tip")}>
                    {formatSignificant(result.moment_factor, 4, locale)}
                  </ResultValue>
                )}
              </ResultValues>
              <Notes notes={result.notes} />
            </Panel>
            <Panel title={t("bonded.chart")}>
              <XYChart
                series={series}
                xLabel={t("joints.chart.position")}
                yLabel={t("joints.chart.stress")}
                title={t("bonded.chart")}
                name="klebverbindung"
                data={() => curveTable(t("bonded.chart"), t("joints.chart.position"), series)}
              />
            </Panel>
          </>
        )}
      </div>
    </CalculationPage>
  );
}
