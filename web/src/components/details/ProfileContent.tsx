import { useState } from "react";
import { useAtom } from "jotai";
import { Grid2x2Plus } from "lucide-react";
import type { ProfileInput } from "../../lib/generated/ProfileInput";
import type { ProfileResult } from "../../lib/generated/ProfileResult";
import type { ProfileShape } from "../../lib/generated/ProfileShape";
import { formatSignificant, NO_VALUE } from "../../lib/numberFormat";
import { profileDetail, profileInputFamily } from "../../store/detailAtoms";
import { useDetailT, type DetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { CalculationPage, ResultValue, ResultValues } from "../CalculationPage";
import { Panel } from "../Panel";
import { Quantity } from "../Quantity";
import { ReserveValue } from "../ReserveValue";
import { SafeNumberInput } from "../SafeNumberInput";
import { TableActions } from "../TableActions";
import { Tabs } from "../Tabs";
import { Explained, Failure, Field, Label, Notes } from "./common";
import { LaminateSelect } from "./LaminateSelect";
import { ProfileSketch } from "./ProfileSketch";
import { StiffenerDialog } from "./StiffenerDialog";
import { HAS_TOP, HAS_BOTTOM, profileCritical } from "./results";
import { useDetail } from "./useDetail";
import { FieldSelect } from "../Field";

const SHAPES: readonly ProfileShape[] = ["i", "c", "t", "l", "hat", "box", "rect"];
/** The factors of the column buckling load, in the order of their texts. */
const FIXITIES = [1, 2.046, 4, 0.25] as const;

type Tab = "section" | "loads";

function wallTable(result: ProfileResult, t: DetailT) {
  return {
    title: t("profile.out.title"),
    columns: [
      { key: "wall", label: t("profile.out.wall") },
      { key: "ncrit", label: `${t("profile.out.local")} [N/mm]` },
      { key: "rfb", label: t("profile.out.reserve.local"), category: "reserveFactor" as const },
      { key: "rfs", label: t("profile.out.reserve.strength"), category: "reserveFactor" as const },
    ],
    rows: result.walls.map((w) => [t(`profile.part.${w.part}`), w.buckling_load, w.buckling_reserve, w.strength_reserve]),
  };
}

export function ProfileContent({ laminateId }: { laminateId: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const [input, setInput] = useAtom(profileInputFamily(laminateId));
  const { data: result, thrown, loading } = useDetail(profileDetail, laminateId);
  const [tab, setTab] = useState<Tab>("section");
  const [stiffener, setStiffener] = useState(false);
  const set = (patch: Partial<ProfileInput>) => setInput((current) => ({ ...current, ...patch }));
  const top = HAS_TOP.includes(input.shape);
  const bottom = HAS_BOTTOM.includes(input.shape);
  const number = (v: number, unit: string) => `${formatSignificant(v, 5, locale)} ${unit}`;
  const force = (key: "force_n" | "moment_y" | "moment_z" | "torque", label: string, unit: string) => (
    <Field label={label}>
      <SafeNumberInput value={input[key]} signed unit={unit} onChange={(value) => set({ [key]: value })} />
    </Field>
  );
  const smallest = result?.critical;

  return (
    <CalculationPage>
      <section className="panel module-input">
        <Tabs
          label={t("profile.profileModuleData.name")}
          value={tab}
          onChange={setTab}
          tabs={(["section", "loads"] as const).map((id) => ({ id, label: t(`profile.in.tab.${id}`) }))}
        />
        {tab === "section" ? (
          <div className="calc-fields">
            <Field label={t("profile.in.shape")} className="full">
              <FieldSelect value={input.shape} onChange={(e) => set({ shape: e.target.value as ProfileShape })}>
                {SHAPES.map((shape) => (
                  <option key={shape} value={shape}>
                    {t(`profile.in.shape.${shape}`)}
                  </option>
                ))}
              </FieldSelect>
            </Field>
            <Field label={t("profile.in.web.height")}>
              <Quantity category="thickness" value={input.web_height} onChange={(web_height) => set({ web_height })} />
            </Field>
            {top && (
              <Field label={t("profile.in.flange.width.top")}>
                <Quantity category="thickness" value={input.flange_width_top} onChange={(flange_width_top) => set({ flange_width_top })} />
              </Field>
            )}
            {bottom && (
              <Field label={t("profile.in.flange.width.bottom")}>
                <Quantity category="thickness" value={input.flange_width_bottom} onChange={(flange_width_bottom) => set({ flange_width_bottom })} />
              </Field>
            )}
            {(top || bottom) && (
              <LaminateSelect
                label={t("profile.in.flange")}
                className="full"
                own={laminateId}
                value={input.flange}
                onChange={(flange) => set({ flange })}
              />
            )}
            <Explained
              about={t("page.inputs")}
              items={[
                [t("profile.in.web.height"), t("profile.in.web.height.tip")],
                [t("profile.in.flange.width.top"), t("profile.in.flange.width.top.tip")],
                [t("profile.in.flange.width.bottom"), t("profile.in.flange.width.bottom.tip")],
                [t("profile.in.flange"), t("profile.in.flange.tip")],
              ]}
            />
          </div>
        ) : (
          <div className="calc-fields">
            <Field label={t("profile.in.length")}>
              <Quantity category="thickness" value={input.length} onChange={(length) => set({ length })} />
            </Field>
            <Field label={t("profile.in.fixity")}>
              <FieldSelect value={input.fixity} onChange={(e) => set({ fixity: Number(e.target.value) })}>
                {FIXITIES.map((value, i) => (
                  <option key={value} value={value}>
                    {t(`profile.in.fixity.${i as 0 | 1 | 2 | 3}`)}
                  </option>
                ))}
                {!(FIXITIES as readonly number[]).includes(input.fixity) && (
                  <option value={input.fixity}>C = {formatSignificant(input.fixity, 4, locale)}</option>
                )}
              </FieldSelect>
            </Field>
            {force("force_n", t("profile.in.force.n"), "N")}
            {force("moment_y", t("profile.in.moment.y"), "Nmm")}
            {force("moment_z", t("profile.in.moment.z"), "Nmm")}
            {force("torque", t("profile.in.torque"), "Nmm")}
            <Explained
              about={t("page.inputs")}
              items={[
                [t("profile.in.fixity"), t("profile.in.fixity.tip")],
                [t("profile.in.force.n"), t("profile.in.force.n.tip")],
                [t("profile.in.moment.y"), t("profile.in.moment.y.tip")],
                [t("profile.in.moment.z"), t("profile.in.moment.z.tip")],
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
            <Panel title={t("profile.out.title")} tools={<TableActions table={() => wallTable(result, t)} name="profil-waende" />}>
              <div className="details-pair">
                <ProfileSketch input={input} result={result} />
                <div>
                  <ResultValues>
                    {smallest && (
                      <ResultValue label={t("profile.out.critical")} note={profileCritical(result, t)}>
                        <ReserveValue value={smallest.reserve_factor} />
                      </ResultValue>
                    )}
                    <ResultValue label={t("profile.out.column")}>{number(result.column_load, "N")}</ResultValue>
                    {result.column_reserve !== null && (
                      <ResultValue label={t("profile.out.reserve.column")}>
                        <ReserveValue value={result.column_reserve} />
                      </ResultValue>
                    )}
                  </ResultValues>
                  <div className="calc-wide">
                    <table className="data-table">
                      <thead>
                        <tr>
                          <th>{t("profile.out.wall")}</th>
                          <th className="num">
                            <Label text={t("profile.out.local")} />
                            <small>N/mm</small>
                          </th>
                          <th className="num">{t("profile.out.reserve.local")}</th>
                          <th className="num">{t("profile.out.reserve.strength")}</th>
                        </tr>
                      </thead>
                      <tbody>
                        {result.walls.map((wall) => (
                          <tr key={wall.part} className={[wall.buckling_reserve, wall.strength_reserve].some((rf) => rf !== null && rf < 1) ? "failed" : undefined}>
                            <td>{t(`profile.part.${wall.part}`)}</td>
                            <td className="num">{formatSignificant(wall.buckling_load, 4, locale)}</td>
                            {[wall.buckling_reserve, wall.strength_reserve].map((rf, i) => (
                              <td key={i} className={rf !== null && rf < 1 ? "num failing" : "num"}>
                                {rf === null ? NO_VALUE : <ReserveValue value={rf} />}
                              </td>
                            ))}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                  <div className="details-actions">
                    <button type="button" onClick={() => setStiffener(true)}>
                      <Grid2x2Plus size={16} aria-hidden="true" /> {t("profile.out.stiffener")}
                    </button>
                  </div>
                </div>
              </div>
              <Notes notes={result.notes} />
            </Panel>
            <Panel title={t("profile.stiffness")}>
              <ResultValues>
                <ResultValue label={t("profile.info.ea")}>{number(result.ea, "N")}</ResultValue>
                <ResultValue label={<Label text={t("profile.info.eiY")} />}>{number(result.ei_y, "Nmm²")}</ResultValue>
                <ResultValue label={<Label text={t("profile.info.eiZ")} />}>{number(result.ei_z, "Nmm²")}</ResultValue>
                <ResultValue label={<Label text={t("profile.info.eiYZ")} />}>
                  {number(Math.abs(result.ei_yz) < 1e-9 * result.ei_y ? 0 : result.ei_yz, "Nmm²")}
                </ResultValue>
                <ResultValue label={t("profile.info.gj")}>{number(result.gj, "Nmm²")}</ResultValue>
                <ResultValue label={t("profile.info.centroid")}>
                  {[result.y, result.z].map((v) => formatSignificant(Math.abs(v) < 1e-9 * input.web_height ? 0 : v, 4, locale)).join(" / ")} mm
                </ResultValue>
                {/* The core has t/mm; a metre of it weighs that many grams. */}
                <ResultValue label={t("profile.info.mass")}>{number(result.mass * 1e9, "g/m")}</ResultValue>
              </ResultValues>
            </Panel>
            {stiffener && <StiffenerDialog result={result} name={t("profile.profileModuleData.name")} onClose={() => setStiffener(false)} />}
          </>
        )}
      </div>
    </CalculationPage>
  );
}
