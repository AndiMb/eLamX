import { useState } from "react";
import { useAtom } from "jotai";
import type { BoltedJointInput } from "../../lib/generated/BoltedJointInput";
import type { BoltedJointResult } from "../../lib/generated/BoltedJointResult";
import type { BoltedPartner } from "../../lib/generated/BoltedPartner";
import type { Fastener } from "../../lib/generated/Fastener";
import { formatSignificant, NO_VALUE } from "../../lib/numberFormat";
import { boltedJointDetail, boltedJointInputFamily } from "../../store/detailAtoms";
import { useDetailT, type DetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { CalculationPage, ResultValue, ResultValues } from "../CalculationPage";
import { Panel } from "../Panel";
import { Quantity } from "../Quantity";
import { QuantityDisplay } from "../QuantityDisplay";
import { ReserveValue } from "../ReserveValue";
import { SafeNumberInput } from "../SafeNumberInput";
import { TableActions } from "../TableActions";
import { Tabs } from "../Tabs";
import { BoltedSketch } from "./BoltedSketch";
import { Explained, Failure, Field, Notes } from "./common";
import { LaminateSelect } from "./LaminateSelect";
import { worstBolt } from "./results";
import { useDetail } from "./useDetail";
import { FieldSelect } from "../Field";

const FASTENERS: readonly [Fastener, "joints.in.fastener.composite.bolted" | "joints.in.fastener.metal.bolted" | "joints.in.fastener.metal.riveted"][] = [
  ["composite_bolted", "joints.in.fastener.composite.bolted"],
  ["metal_bolted", "joints.in.fastener.metal.bolted"],
  ["metal_riveted", "joints.in.fastener.metal.riveted"],
];
const MAX_BOLTS = 10;
/** A steel strap to start from; both values are there to be changed. */
const PLATE: BoltedPartner = { kind: "plate", e: 70_000, t: 5 };

type Tab = "joint" | "parts" | "strength";

/** One line per check, as copied and as shown. */
function checkTable(result: BoltedJointResult, t: DetailT) {
  return {
    title: t("joints.out.title"),
    columns: [
      { key: "check", label: t("joints.out.check") },
      { key: "stress", label: t("joints.out.stress"), category: "stress" as const },
      { key: "rf", label: t("joints.out.reserve"), category: "reserveFactor" as const },
      { key: "bolt", label: t("joints.out.bolt"), decimals: 0 },
    ],
    rows: result.checks.map((check) => {
      const at = worstBolt(check);
      return [t(`bolted.check.${check.check}`), check.stresses[at], check.reserve_factors?.[at] ?? null, at + 1];
    }),
  };
}

export function BoltedJointContent({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const [input, setInput] = useAtom(boltedJointInputFamily(laminateId));
  const { data: result, thrown, loading } = useDetail(boltedJointDetail, laminateId);
  const [tab, setTab] = useState<Tab>("joint");
  const set = (patch: Partial<BoltedJointInput>) => setInput((current) => ({ ...current, ...patch }));
  const { partner } = input;
  const strength = (key: "allow_tension" | "allow_bearing" | "allow_shearout" | "allow_bolt_shear", label: string) => (
    <Field label={label}>
      <Quantity optional category="stress" value={input[key]} onChange={(value) => set({ [key]: value })} />
    </Field>
  );

  return (
    <CalculationPage>
      <section className="panel module-input">
        <Tabs
          label={t("joints.boltedJointModuleData.name")}
          value={tab}
          onChange={setTab}
          tabs={(["joint", "parts", "strength"] as const).map((id) => ({ id, label: t(`joints.in.tab.${id}`) }))}
        />
        {tab === "joint" && (
          <div className="calc-fields">
            <Field label={t("joints.in.shearPlanes")}>
              <FieldSelect value={input.shear_planes} onChange={(e) => set({ shear_planes: Number(e.target.value) })}>
                <option value={1}>{t("joints.in.shearPlanes.1")}</option>
                <option value={2}>{t("joints.in.shearPlanes.2")}</option>
              </FieldSelect>
            </Field>
            <Field label={t("joints.in.bolts")}>
              <FieldSelect value={input.bolts} onChange={(e) => set({ bolts: Number(e.target.value) })}>
                {Array.from({ length: MAX_BOLTS }, (_, i) => (
                  <option key={i} value={i + 1}>
                    {i + 1}
                  </option>
                ))}
              </FieldSelect>
            </Field>
            <Field label={t("joints.in.load")}>
              <Quantity optional category="force" signed value={input.load} onChange={(load) => set({ load })} />
            </Field>
            <Field label={t("joints.in.diameter")}>
              <Quantity category="thickness" value={input.diameter} onChange={(diameter) => set({ diameter })} />
            </Field>
            <Field label={t("joints.in.pitch.width")}>
              <Quantity category="thickness" value={input.pitch_width} onChange={(pitch_width) => set({ pitch_width })} />
            </Field>
            {input.bolts > 1 && (
              <Field label={t("joints.in.pitch.length")}>
                <Quantity category="thickness" value={input.pitch_length} onChange={(pitch_length) => set({ pitch_length })} />
              </Field>
            )}
            <Field label={t("joints.in.edge.distance")}>
              <Quantity category="thickness" value={input.edge_distance} onChange={(edge_distance) => set({ edge_distance })} />
            </Field>
            <Explained
              about={t("page.inputs")}
              items={[
                [t("joints.in.shearPlanes"), t("joints.in.shearPlanes.tip")],
                [t("joints.in.bolts"), t("joints.in.bolts.tip")],
                [t("joints.in.load"), t("joints.in.load.tip")],
                [t("joints.in.pitch.width"), t("joints.in.pitch.width.tip")],
                [t("joints.in.edge.distance"), t("joints.in.edge.distance.tip")],
              ]}
            />
          </div>
        )}
        {tab === "parts" && (
          <div className="calc-fields">
            <Field label={t("joints.in.partnerType")} className="full">
              <FieldSelect
                value={partner.kind === "plate" ? "plate" : "laminate"}
                onChange={(e) => set({ partner: e.target.value === "plate" ? PLATE : { kind: "same" } })}
              >
                <option value="laminate">{t("joints.in.partnerType.false")}</option>
                <option value="plate">{t("joints.in.partnerType.true")}</option>
              </FieldSelect>
            </Field>
            {partner.kind === "plate" ? (
              <>
                <Field label={t("joints.in.partner.e")}>
                  <Quantity category="stiffness" value={partner.e} onChange={(e) => set({ partner: { ...partner, e } })} />
                </Field>
                <Field label={t("joints.in.partner.t")}>
                  <Quantity category="thickness" value={partner.t} onChange={(thickness) => set({ partner: { ...partner, t: thickness } })} />
                </Field>
              </>
            ) : (
              <LaminateSelect
                label={t("joints.in.partner")}
                className="full"
                own={laminateId}
                value={partner.kind === "laminate" ? partner.uuid : null}
                onChange={(uuid) => set({ partner: uuid ? { kind: "laminate", uuid } : { kind: "same" } })}
              />
            )}
            <Field label={t("joints.in.bolt.e")}>
              <Quantity category="stiffness" value={input.bolt_e} onChange={(bolt_e) => set({ bolt_e })} />
            </Field>
            <Field label={t("joints.in.fastener")}>
              <FieldSelect value={input.fastener} onChange={(e) => set({ fastener: e.target.value as Fastener })}>
                {FASTENERS.map(([id, key]) => (
                  <option key={id} value={id}>
                    {t(key)}
                  </option>
                ))}
              </FieldSelect>
            </Field>
            <Explained
              about={t("page.inputs")}
              items={[
                [t("joints.in.partner"), t("joints.in.partner.tip")],
                [t("joints.in.partner.t"), t("joints.in.partner.t.tip")],
                [t("joints.in.fastener"), t("joints.in.fastener.tip")],
              ]}
            />
          </div>
        )}
        {tab === "strength" && (
          <div className="calc-fields">
            {strength("allow_tension", t("joints.in.allow.tension"))}
            {strength("allow_bearing", t("joints.in.allow.bearing"))}
            {strength("allow_shearout", t("joints.in.allow.shearout"))}
            {strength("allow_bolt_shear", t("joints.in.allow.bolt.shear"))}
            <Field label={t("joints.in.relief.c")}>
              <SafeNumberInput value={input.relief_c} onChange={(relief_c) => set({ relief_c })} />
            </Field>
            <Explained
              about={t("page.inputs")}
              items={[
                [t("joints.in.allow.tension"), t("joints.in.allow.tension.tip")],
                [t("joints.in.relief.c"), t("joints.in.relief.c.tip")],
              ]}
            >
              {t("bolted.strengths")}
            </Explained>
          </div>
        )}
      </section>

      <div className="module-results">
        {thrown && <Failure thrown={thrown} />}
        {loading && <p className="hint">{t("results.computing")}</p>}
        <Panel title={t("bolted.sketch")}>
          <BoltedSketch input={input} loads={result?.loads ?? null} critical={result?.critical?.bolt ?? null} />
        </Panel>
        {result && (
          <Panel title={t("joints.out.title")} tools={<TableActions table={() => checkTable(result, t)} name="bolzenverbindung" />}>
            {result.critical && (
              <ResultValues>
                <ResultValue label={t("joints.out.critical")} note={`${t(`bolted.check.${result.critical.check}`)}, ${t("joints.out.bolt")} ${result.critical.bolt}`}>
                  <ReserveValue value={result.critical.reserve_factor} />
                </ResultValue>
              </ResultValues>
            )}
            <div className="details-pair">
              <div className="calc-wide">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>{t("joints.out.check")}</th>
                      <th className="num">{t("joints.out.stress")}</th>
                      <th className="num">{t("joints.out.reserve")}</th>
                      <th className="num">{t("joints.out.bolt")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {result.checks.map((check) => {
                      const at = worstBolt(check);
                      const reserve = check.reserve_factors?.[at] ?? null;
                      return (
                        <tr key={check.check} className={reserve !== null && reserve < 1 ? "failed" : undefined}>
                          <td>{t(`bolted.check.${check.check}`)}</td>
                          <td className="num">
                            <QuantityDisplay category="stress" value={check.stresses[at]} />
                          </td>
                          <td className={reserve !== null && reserve < 1 ? "num failing" : "num"}>
                            {reserve === null ? NO_VALUE : <ReserveValue value={reserve} />}
                          </td>
                          <td className="num">{at + 1}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              <div className="calc-wide">
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>{t("joints.out.bolt")}</th>
                      <th className="num">
                        {t("joints.out.load")}
                        <small>N</small>
                      </th>
                      <th className="num">
                        {t("joints.out.bypass")}
                        <small>N</small>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {result.loads.map((load, i) => (
                      <tr key={i}>
                        <td>{i + 1}</td>
                        <td className="num">{formatSignificant(load, 5, locale)}</td>
                        <td className="num">{formatSignificant(withoutRest(result.bypass[i], input.load), 5, locale)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
            <Notes notes={result.notes} />
          </Panel>
        )}
      </div>
    </CalculationPage>
  );
}

/** The load past the last bolt is a difference that leaves a remainder. */
const withoutRest = (bypass: number, load: number | null) => (Math.abs(bypass) < 1e-9 * Math.abs(load ?? 0) ? 0 : bypass);
