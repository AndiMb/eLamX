import { useAtomValue, useSetAtom } from "jotai";
import type { InterlaminarResult } from "../../lib/generated/InterlaminarResult";
import type { TransverseForces } from "../../lib/generated/TransverseForces";
import { formatSignificant, NO_VALUE } from "../../lib/numberFormat";
import { shearDetail } from "../../store/detailAtoms";
import { layerContributionsFamily } from "../../store/derivedAtoms";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf } from "../../store/laminateAtoms";
import { useDetailT, type DetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { ResultValue, ResultValues } from "../CalculationPage";
import { ReserveValue } from "../ReserveValue";
import { SafeNumberInput } from "../SafeNumberInput";
import { TableActions } from "../TableActions";
import { Explained, Failure, Field, Label, Notes } from "./common";
import { Fold } from "./Fold";
import { XYChart, type XYSeries } from "./XYChart";
import { useDetail } from "./useDetail";

/** Every ply from the bottom up, a parabola through its three stresses. */
function curve(result: InterlaminarResult, of: "tau_xz" | "tau_yz"): (readonly [number, number])[] {
  return [...result.plies]
    .sort((a, b) => a.z - b.z)
    .flatMap((ply) => {
      const { bottom, middle, top } = ply[of];
      return Array.from({ length: 11 }, (_, i) => {
        const u = i / 5 - 1;
        const value = middle + ((top - bottom) / 2) * u + ((top + bottom) / 2 - middle) * u * u;
        return [value, ply.z + (u * ply.thickness) / 2] as const;
      });
    });
}

function shearTable(result: InterlaminarResult, angles: readonly number[], t: DetailT) {
  return {
    title: t("shear.title"),
    columns: [
      { key: "nr", label: t("layers.column.nr") },
      { key: "angle", label: t("layers.column.angle"), category: "angle" as const },
      { key: "t13", label: "max τ13", category: "stress" as const },
      { key: "t23", label: "max τ23", category: "stress" as const },
      { key: "rf", label: "RF", category: "reserveFactor" as const },
      { key: "z", label: "z", category: "thickness" as const },
    ],
    rows: result.plies.map((ply, i) => [
      ply.layer_number,
      angles[i] ?? null,
      ply.tau_13.extreme,
      ply.tau_23.extreme,
      ply.reserve_factor,
      ply.critical_z,
    ]),
  };
}

/** Shear between the plies from the transverse forces of the open load case. */
export function ShearSection({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));
  const setConfig = useSetAtom(laminateConfigFamily(laminateId));
  const plies = useAtomValue(layerContributionsFamily(laminateId)) ?? [];
  const { data: result, thrown } = useDetail(shearDetail, laminateId);
  const forces: TransverseForces = loadCase.transverse ?? { q_x: 0, q_y: 0 };
  const set = (patch: Partial<TransverseForces>) =>
    setConfig((c) => ({
      ...c,
      loadCases: loadCasesOf(c).map((each) => {
        if (each.id !== loadCase.id) return each;
        const { transverse: _, ...rest } = each;
        const next = { ...forces, ...patch };
        return next.q_x === 0 && next.q_y === 0 ? rest : { ...rest, transverse: next };
      }),
    }));
  const angles = plies.map((p) => p.angle_deg);
  const series: XYSeries[] = result
    ? [
        { label: "τxz", color: 0, points: curve(result, "tau_xz") },
        { label: "τyz", color: 1, points: curve(result, "tau_yz") },
      ]
    : [];
  const number = (v: number, unit: string) => `${formatSignificant(v, 4, locale)} ${unit}`;

  return (
    <Fold title={t("shear.title")} used={loadCase.transverse !== undefined}>
      <div className="calc-fields">
        <Field label={t("field.q_x")}>
          <SafeNumberInput value={forces.q_x} unit="N/mm" signed onChange={(q_x) => set({ q_x })} />
        </Field>
        <Field label={t("field.q_y")}>
          <SafeNumberInput value={forces.q_y} unit="N/mm" signed onChange={(q_y) => set({ q_y })} />
        </Field>
        <Explained about={t("page.inputs")} items={[[`${t("field.q_x")}, ${t("field.q_y")}`, t("shear.forces.tip")]]}>
          {t("shear.strengths")}
        </Explained>
      </div>
      {thrown && <Failure thrown={thrown} />}
      {result && (
        <>
          <ResultValues>
            {result.critical !== null && result.plies[result.critical]?.reserve_factor != null && (
              <ResultValue label={t("joints.out.critical")} note={t("tube.layer", { value: result.plies[result.critical].layer_number })}>
                <ReserveValue value={result.plies[result.critical].reserve_factor!} />
              </ResultValue>
            )}
            {result.stiffness && (
              <>
                {(
                  [
                    ["H_11", 0, 0],
                    ["H_22", 1, 1],
                    ["H_12", 0, 1],
                  ] as const
                ).map(([name, i, j]) => (
                  <ResultValue key={name} label={<Label text={name} />}>
                    {number(result.stiffness![i][j], "N/mm")}
                  </ResultValue>
                ))}
              </>
            )}
            {result.correction && (
              <ResultValue label={<Label text="k_1 / k_2" />}>
                {result.correction.map((k) => formatSignificant(k, 4, locale)).join(" / ")}
              </ResultValue>
            )}
          </ResultValues>
          <div className="details-pair">
            <div>
              <div className="calc-stepper">
                <TableActions table={() => shearTable(result, angles, t)} name="interlaminarer-schub" />
              </div>
              <div className="calc-wide">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>{t("layers.column.nr")}</th>
                      <th className="num">{t("layers.column.angle")}</th>
                      <th className="num">
                        max τ<sub>13</sub>
                        <small>MPa</small>
                      </th>
                      <th className="num">
                        max τ<sub>23</sub>
                        <small>MPa</small>
                      </th>
                      <th className="num">RF</th>
                      <th className="num">
                        z<small>mm</small>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {result.plies.map((ply, i) => {
                      const failing = ply.reserve_factor !== null && ply.reserve_factor < 1;
                      return (
                        <tr key={ply.layer_number} className={failing ? "failed" : undefined}>
                          <td>{ply.layer_number}</td>
                          <td className="num">{angles[i] === undefined ? NO_VALUE : `${formatSignificant(angles[i], 4, locale)}°`}</td>
                          <td className="num">{formatSignificant(ply.tau_13.extreme, 4, locale)}</td>
                          <td className="num">{formatSignificant(ply.tau_23.extreme, 4, locale)}</td>
                          <td className={failing ? "num failing" : "num"}>{ply.reserve_factor === null ? NO_VALUE : <ReserveValue value={ply.reserve_factor} />}</td>
                          <td className="num">{ply.critical_z === null ? NO_VALUE : formatSignificant(ply.critical_z, 4, locale)}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
            <XYChart
              series={series}
              xLabel="τ [MPa]"
              yLabel="z [mm]"
              title={t("shear.chart")}
              name="interlaminarer-schub"
              zero="x"
              tightX={false}
              data={() => ({
                title: t("shear.chart"),
                columns: [{ key: "z", label: "z [mm]" }, ...series.map((s) => ({ key: s.label, label: `${s.label} [MPa]` }))],
                rows: series[0].points.map(([value, z], i) => [z, value, series[1].points[i][0]]),
              })}
            />
          </div>
          <Notes notes={result.notes} />
        </>
      )}
    </Fold>
  );
}
