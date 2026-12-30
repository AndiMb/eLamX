import { useAtomValue, useSetAtom } from "jotai";
import { ListChecks } from "lucide-react";
import { formatSignificantBeside, NO_VALUE } from "../../lib/numberFormat";
import { PLACE_KEYS } from "../../lib/failureMetric";
import { reserveOf } from "../../lib/strengthVerdict";
import { checkName } from "../../lib/types";
import { caseVerdictsFamily, materialsByIdAtom, type CaseVerdict } from "../../store/knownReservesAtoms";
import { selectedLoadCaseFamily } from "../../store/laminateAtoms";
import { failureModeLabel, useLocale } from "../../i18n";
import { useDetailT, type DetailT } from "../../i18n/details";
import { ReserveValue } from "../ReserveValue";
import { TableActions } from "../TableActions";
import { Notes } from "./common";
import { DetailDialog } from "./DetailDialog";

function casesTable(cases: CaseVerdict[], t: DetailT, locale: "en" | "de") {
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
    rows: cases.map((c) => [c.loadCase.name, reserveOf(c.verdict), ...placeCells(c, t, locale), c.shear]),
  };
}

function placeCells({ verdict }: CaseVerdict, t: DetailT, locale: "en" | "de") {
  if (verdict?.state !== "holds" && verdict?.state !== "fails") return [null, null, null, null];
  if (verdict.place === "shear") return [verdict.layerNumber, t("strength.shear.place"), null, null];
  return [
    verdict.layerNumber,
    t(PLACE_KEYS[verdict.place]),
    checkName(verdict.criterion, verdict.level, t, locale),
    failureModeLabel(locale, verdict.mode) || null,
  ];
}

/** Why a load case has no reserve factor, or null if it has one. */
function useReason() {
  const t = useDetailT();
  const materials = useAtomValue(materialsByIdAtom);
  return ({ verdict, error }: CaseVerdict): string | null => {
    if (error) return t("coreError.plain", { message: error });
    switch (verdict?.state) {
      case undefined:
        return "…";
      case "holds":
      case "fails":
        return null;
      case "unloaded":
        return t("cases.unloaded");
      case "missingStrengths":
        return t(verdict.shear ? "strength.shear.missing" : "verdict.missingStrengths", {
          names: verdict.materialIds.map((id) => materials[id]?.name ?? "?").join(", "),
        });
      case "noShear":
        return t("strength.shear.none");
      case "notANumber":
        return t("verdict.notANumber", { plies: verdict.layerNumbers.join(", ") });
      case "noPlies":
        return t("results.noPlies");
    }
  };
}

/** The strength under every load case of the laminate, the worst one marked. */
export function LoadCasesDialog({ laminateId, onClose }: { laminateId: string; onClose: () => void }) {
  const t = useDetailT();
  const locale = useLocale();
  const reasonOf = useReason();
  const cases = useAtomValue(caseVerdictsFamily(laminateId));
  const select = useSetAtom(selectedLoadCaseFamily(laminateId));
  const calculated = cases.every((c) => c.verdict || c.error);
  const worst = cases.reduce<CaseVerdict | null>((least, c) => {
    const reserve = reserveOf(c.verdict);
    return reserve !== null && reserve < (reserveOf(least?.verdict) ?? Infinity) ? c : least;
  }, null);
  const incomplete = cases.some((c) => reserveOf(c.verdict) === null && c.verdict?.state !== "unloaded");
  // Temperature and moisture alone break it, whatever the load.
  const residual = cases.some((c) => c.loadCase.keepHygrothermalConstant && reserveOf(c.verdict) === 0);

  return (
    <DetailDialog title={t("cases.title")} icon={ListChecks} wide onClose={onClose}>
      {calculated && (
        <>
          <div className="calc-stepper">
            <p>
              {worst
                ? t("cases.worst", { value: formatSignificantBeside(reserveOf(worst.verdict)!, 1, 4, locale), name: worst.loadCase.name })
                : t("cases.none")}
              {incomplete && <> {t("cases.incomplete")}</>}
            </p>
            <TableActions table={() => casesTable(cases, t, locale)} name="lastfaelle" />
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
                {cases.map((each) => {
                  const { id, name } = each.loadCase;
                  const [ply, place, criterion, mode] = placeCells(each, t, locale);
                  const reserve = reserveOf(each.verdict);
                  const reason = reasonOf(each);
                  const failing = reserve !== null && reserve < 1;
                  return (
                    <tr key={id} className={[failing && "failed", each === worst && "critical"].filter(Boolean).join(" ") || undefined}>
                      <td>
                        <button
                          type="button"
                          className="link-button"
                          onClick={() => {
                            select(id);
                            onClose();
                          }}
                        >
                          {name}
                        </button>
                      </td>
                      {reason !== null ? (
                        <td colSpan={6}>{reason}</td>
                      ) : (
                        <>
                          <td className={failing ? "num failing" : "num"}>
                            <ReserveValue value={reserve!} />
                          </td>
                          <td className="num">{ply}</td>
                          <td>{place}</td>
                          <td>{criterion ?? NO_VALUE}</td>
                          <td>{mode ?? NO_VALUE}</td>
                          <td className={each.shear !== null && each.shear < 1 ? "num failing" : "num"}>
                            {each.shear !== null ? <ReserveValue value={each.shear} /> : NO_VALUE}
                          </td>
                        </>
                      )}
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <Notes notes={residual ? [{ code: "residual_stresses" }] : []} />
        </>
      )}
    </DetailDialog>
  );
}
