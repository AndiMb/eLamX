import { useState, type ReactNode } from "react";
import { useAtom, useAtomValue } from "jotai";
import type { PressureVesselInput } from "../../lib/generated/PressureVesselInput";
import type { TubeResult } from "../../lib/generated/TubeResult";
import { formatSignificant } from "../../lib/numberFormat";
import { layerContributionsFamily } from "../../store/derivedAtoms";
import { isTube } from "../../lib/isTube";
import { tubeDetail } from "../../store/detailAtoms";
import { pressureVesselInputFamily } from "../../store/pressureVesselAtoms";
import { useDetailT, type DetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { ResultValue, ResultValues } from "../CalculationPage";
import { Panel } from "../Panel";
import { PlyStateTable } from "../PlyStateTable";
import { ReserveValue } from "../ReserveValue";
import { TableActions } from "../TableActions";
import { Explained, Failure, Field, Notes } from "./common";
import { Fold } from "./Fold";
import { tubeCritical } from "./results";
import { useDetail } from "./useDetail";
import { FieldSelect } from "../Field";
import { SafeNumberInput } from "../SafeNumberInput";

/** What the pressure alone does not have. */
export function TubeSection({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const [input, setInput] = useAtom(pressureVesselInputFamily(laminateId));
  const tube = isTube(input);
  // An empty field is no value of the file: without any of them it is an
  // ordinary vessel again.
  const set = (key: "axial_force" | "bending_moment" | "torque" | "length" | "end_caps", value: number | boolean | null) =>
    setInput((current) => {
      const { [key]: _, ...rest } = current as PressureVesselInput;
      return value === null || value === false ? rest : { ...rest, [key]: value };
    });
  const field = (key: "axial_force" | "bending_moment" | "torque" | "length", label: string, unit: string) => (
    <Field label={label}>
      <SafeNumberInput optional
        value={input[key] ?? null}
        signed={key !== "length"}
        {...(key === "length" ? { category: "thickness" as const } : { unit })}
        onChange={(value) => set(key, value)}
      />
    </Field>
  );
  return (
    <>
      <Fold
        title={t("tube.title")}
        used={tube}
        note={
          input.pressure < 0 && (
            <ul className="details-notes">
              <li className="warned">{t("tube.externalPressure")}</li>
            </ul>
          )
        }
      >
        <div className="calc-fields">
          {field("axial_force", t("field.axial_force"), "N")}
          {field("bending_moment", t("field.bending_moment"), "Nmm")}
          {field("torque", t("profile.in.torque"), "Nmm")}
          {field("length", t("profile.in.length"), "mm")}
          <label className="checkbox full">
            <input type="checkbox" checked={input.end_caps ?? false} onChange={(e) => set("end_caps", e.target.checked)} /> {t("tube.endCaps")}
          </label>
          <Explained
            about={t("page.inputs")}
            items={[
              [t("field.axial_force"), t("tube.force.tip")],
              [t("profile.in.length"), t("tube.length.tip")],
              [t("tube.endCaps"), t("tube.endCaps.tip")],
            ]}
          >
            {t("tube.toggle.tip")}
          </Explained>
        </div>
      </Fold>
      {tube && <TubeResults laminateId={laminateId} />}
    </>
  );
}

const wave = (share: TubeResult["shares"][number]) => `${share.axial_waves} × ${share.circumferential_waves}`;

function sharesTable(result: TubeResult, t: DetailT) {
  return {
    title: t("tube.buckling"),
    columns: [
      { key: "load", label: t("tube.share") },
      { key: "present", label: t("tube.present") },
      { key: "classic", label: t("tube.classic") },
      { key: "gamma", label: t("tube.gamma") },
      { key: "allowable", label: t("tube.allowable") },
      { key: "ratio", label: t("tube.ratio") },
      { key: "waves", label: t("tube.waves") },
    ],
    rows: result.shares.map((s) => [t(`tube.share.${s.kind}`), s.present, s.classic, s.knock_down, s.allowable, s.ratio, wave(s)]),
  };
}

function TubeResults({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const { data: result, thrown, loading } = useDetail(tubeDetail, laminateId);
  const plies = useAtomValue(layerContributionsFamily(laminateId));
  const [chosen, setChosen] = useState<"tension" | "compression" | null>(null);
  if (thrown) return <Failure thrown={thrown} />;
  if (!result) return loading ? <p className="hint">{t("results.computing")}</p> : null;

  const { tension, compression } = result;
  const worse = compression && compression.reserve_factor < tension.reserve_factor ? "compression" : "tension";
  const side = compression && (chosen ?? worse) === "compression" ? compression : tension;
  const text = (value: number, unit = "") => `${formatSignificant(value, 4, locale)}${unit && ` ${unit}`}`;
  const value = (label: string, tip: string, shown: ReactNode) => (
    <ResultValue label={label} note={tip}>
      {shown}
    </ResultValue>
  );
  return (
    <>
      <Panel title={t("tube.result")} tools={result.shares.length > 0 && <TableActions table={() => sharesTable(result, t)} name="rohr-beulen" />}>
        <ResultValues>
          {value(t("tube.critical"), tubeCritical(result, t), <ReserveValue value={result.reserve_factor ?? Number.NaN} />)}
          {value(t("tube.strength"), t("tube.strength.tip"), <ReserveValue value={result.strength_reserve_factor ?? Number.NaN} />)}
          {result.buckling_reserve_factor !== null && value(t("tube.buckling"), t("tube.buckling.tip"), <ReserveValue value={result.buckling_reserve_factor} />)}
        </ResultValues>
        {result.shares.length > 0 && (
          <div className="calc-wide">
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t("tube.share")}</th>
                  <th className="num">{t("tube.present")}</th>
                  <th className="num">{t("tube.classic")}</th>
                  <th className="num">{t("tube.gamma")}</th>
                  <th className="num">{t("tube.allowable")}</th>
                  <th className="num">{t("tube.ratio")}</th>
                  <th className="num">{t("tube.waves")}</th>
                </tr>
              </thead>
              <tbody>
                {result.shares.map((share) => (
                  <tr key={share.kind}>
                    <td>{t(`tube.share.${share.kind}`)}</td>
                    {[share.present, share.classic, share.knock_down, share.allowable, share.ratio].map((v, i) => (
                      <td key={i} className="num">
                        {text(v)}
                      </td>
                    ))}
                    <td className="num">{wave(share)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="hint">{t("tube.shares.tip")}</p>
          </div>
        )}
        <Notes notes={result.notes} />
      </Panel>
      <Panel title={t("tube.info")}>
        <ResultValues>
          <ResultValue label="EA">{text(result.ea, "N")}</ResultValue>
          <ResultValue label="EI">{text(result.ei, "Nmm²")}</ResultValue>
          <ResultValue label="GJ">{text(result.gj, "Nmm²")}</ResultValue>
          <ResultValue label={t("tube.twist")}>{text((result.twist * 180_000) / Math.PI, "°/m")}</ResultValue>
        </ResultValues>
      </Panel>
      {plies && (
        <Panel title={t("parts.plies")}>
          <PlyStateTable layers={side.layers} plies={plies} name="rohr-lagen">
            {compression && (
              <FieldSelect
                aria-label={t("tube.side")}
                value={side === compression ? "compression" : "tension"}
                onChange={(e) => setChosen(e.target.value as "tension" | "compression")}
              >
                <option value="tension">{t("tube.tensionSide")}</option>
                <option value="compression">{t("tube.compressionSide")}</option>
              </FieldSelect>
            )}
          </PlyStateTable>
        </Panel>
      )}
    </>
  );
}
