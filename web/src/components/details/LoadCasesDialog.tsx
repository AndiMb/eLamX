import { useAtomValue, useSetAtom } from "jotai";
import { ListChecks } from "lucide-react";
import type { LoadCasesResult } from "../../lib/generated/LoadCasesResult";
import type { LoadCaseSummary } from "../../lib/generated/LoadCaseSummary";
import type { PlyPosition } from "../../lib/generated/PlyPosition";
import { errorText } from "../../lib/details/messages";
import { formatSignificantBeside, NO_VALUE } from "../../lib/numberFormat";
import { checkName } from "../../lib/types";
import { loadCasesDetail } from "../../store/detailAtoms";
import { laminateConfigFamily, loadCasesOf, selectedLoadCaseFamily } from "../../store/laminateAtoms";
import { failureModeLabel, useLocale } from "../../i18n";
import { useDetailT, type DetailT } from "../../i18n/details";
import { ReserveValue } from "../ReserveValue";
import { TableActions } from "../TableActions";
import { Failure, Notes } from "./common";
import { DetailDialog } from "./DetailDialog";
import { useDetail } from "./useDetail";

const PLACES = { top: "common.top", middle: "strength.middle.side", bottom: "common.bottom" } as const satisfies Record<PlyPosition, string>;

function casesTable(result: LoadCasesResult, t: DetailT, locale: "en" | "de") {
  return {
    title: t("cases.title"),
    columns: [
      { key: "case", label: t("loadCase.label") },
      { key: "rf", label: "RF", category: "reserveFactor" as const },
      { key: "ply", label: t("cases.ply"), decimals: 0 },
      { key: "place", label: t("cases.place") },
      { key: "criterion", label: t("layerResults.criterion") },
      { key: "mode", label: t("layerResults.mode") },
      { key: "shear", label: t("cases.shear"), category: "reserveFactor" as const },
    ],
    rows: result.cases.map((c) => [c.name, ...plyCells(c, t, locale), c.shear?.reserve_factor ?? null]),
  };
}

function plyCells({ critical }: LoadCaseSummary, t: DetailT, locale: "en" | "de") {
  if (!critical) return [null, null, null, null, null];
  const { reserve_factor: rf } = critical;
  return [
    Number.isFinite(rf.minimal_reserve_factor) ? rf.minimal_reserve_factor : null,
    critical.layer_number,
    t(PLACES[critical.position]),
    checkName(critical.criterion, critical.level, t, locale),
    failureModeLabel(locale, rf.failure_name) || null,
  ];
}

/** The strength under every load case of the laminate, the worst one marked. */
export function LoadCasesDialog({ laminateId, onClose }: { laminateId: string; onClose: () => void }) {
  const t = useDetailT();
  const locale = useLocale();
  const { data: result, thrown } = useDetail(loadCasesDetail, laminateId);
  const cases = loadCasesOf(useAtomValue(laminateConfigFamily(laminateId)));
  const select = useSetAtom(selectedLoadCaseFamily(laminateId));
  const worst = result && result.critical !== null ? result.cases[result.critical] : null;
  // The same for most of them: once is enough.
  const notes = [...new Map((result?.cases ?? []).flatMap((c) => c.notes).map((note) => [JSON.stringify(note), note])).values()];

  return (
    <DetailDialog title={t("cases.title")} icon={ListChecks} wide onClose={onClose}>
      {thrown && <Failure thrown={thrown} />}
      {result && (
        <>
          <div className="calc-stepper">
            <p>
              {worst?.reserve_factor != null
                ? t("cases.worst", { value: formatSignificantBeside(worst.reserve_factor, 1, 4, locale), name: worst.name })
                : t("cases.none")}
              {result.incomplete && <> {t("cases.incomplete")}</>}
            </p>
            <TableActions table={() => casesTable(result, t, locale)} name="lastfaelle" />
          </div>
          <div className="calc-wide">
            <table className="data-table">
              <thead>
                <tr>
                  <th>{t("loadCase.label")}</th>
                  <th className="num">RF</th>
                  <th className="num">{t("cases.ply")}</th>
                  <th>{t("cases.place")}</th>
                  <th>{t("layerResults.criterion")}</th>
                  <th>{t("layerResults.mode")}</th>
                  <th className="num">{t("cases.shear")}</th>
                </tr>
              </thead>
              <tbody>
                {result.cases.map((each, i) => {
                  const [, ply, place, criterion, mode] = plyCells(each, t, locale);
                  const reserve = each.critical?.reserve_factor.minimal_reserve_factor;
                  const failing = each.reserve_factor !== null && each.reserve_factor < 1;
                  return (
                    <tr key={cases[i]?.id ?? i} className={[failing && "failed", i === result.critical && "critical"].filter(Boolean).join(" ") || undefined}>
                      <td>
                        <button
                          type="button"
                          className="link-button"
                          onClick={() => {
                            if (cases[i]) select(cases[i].id);
                            onClose();
                          }}
                        >
                          {each.name}
                        </button>
                      </td>
                      {each.error ? (
                        <td colSpan={6}>{errorText(each.error, { t, locale })}</td>
                      ) : each.unloaded && !each.has_shear ? (
                        <td colSpan={6}>{t("cases.unloaded")}</td>
                      ) : (
                        <>
                          <td className={reserve !== undefined && reserve < 1 ? "num failing" : "num"}>
                            {reserve === undefined || reserve === Infinity ? NO_VALUE : <ReserveValue value={reserve} />}
                          </td>
                          <td className="num">{ply ?? NO_VALUE}</td>
                          <td>{place ?? NO_VALUE}</td>
                          <td>{criterion ?? NO_VALUE}</td>
                          <td>{mode ?? NO_VALUE}</td>
                          <td className={each.shear && each.shear.reserve_factor < 1 ? "num failing" : "num"}>
                            {each.shear ? <ReserveValue value={each.shear.reserve_factor} /> : NO_VALUE}
                          </td>
                        </>
                      )}
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <Notes notes={notes} />
        </>
      )}
    </DetailDialog>
  );
}
