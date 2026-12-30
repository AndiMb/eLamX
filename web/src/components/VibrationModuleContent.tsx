import { Link } from "react-router-dom";
import { vibrationFormula, howProps } from "../lib/formulas";
import { useAtom, useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import {
  loadableVibrationFamily,
  selectedVibrationModeFamily,
  vibrationErrorFamily,
  vibrationInputFamily,
  vibrationModeListFamily,
  vibrationSummaryFamily,
} from "../store/vibrationAtoms";
import type { VibrationInputDto } from "../lib/types";
import { CalculationPage } from "./CalculationPage";
import { Info } from "./Info";
import { PlateSizeFields, PlateSupportFields } from "./PlateSupportFields";
import { PlateTabs } from "./PlateTabs";
import { VibrationShapeView } from "./charts/VibrationShapeView";
import { HowWasThisComputed } from "./HowWasThisComputed";
import { PlateCheckList } from "./PlateCheckList";
import { hasBlockingCheck, plateChecks } from "../lib/plateChecks";
import { formatSignificant } from "../lib/numberFormat";
import { Panel } from "./Panel";
import { TableActions } from "./TableActions";
import { vibrationModesTable } from "../lib/tables";
import { useLocale, useT } from "../i18n";

// Free vibration of a rectangular plate cut from this laminate.
//
// The buckling module without a load. That is not a simplification for the
// UI's sake: it is the difference between the two analyses, which otherwise
// share the stiffness matrix, the stiffeners, the edge conditions, the Ritz
// term counts and the eigensolver. What stands in the load's place is the
// laminate's mass, which comes from the ply densities - so a material without
// one makes this module, and only this module, refuse to compute.

export function VibrationModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [input, setInput] = useAtom(vibrationInputFamily(laminateId));
  const summary = useAtomValue(vibrationSummaryFamily(laminateId));
  const modes = useAtomValue(vibrationModeListFamily(laminateId));
  const error = useAtomValue(vibrationErrorFamily(laminateId));
  const loadableState = useAtomValue(loadableVibrationFamily(laminateId));

  const checks = plateChecks(input);
  const blocked = hasBlockingCheck(checks);

  const [selected, setSelected] = useAtom(selectedVibrationModeFamily(laminateId));
  const active = modes ? Math.min(selected, modes.length - 1) : 0;

  const patch = (values: Partial<VibrationInputDto>) => setInput((current) => ({ ...current, ...values }));

  return (
    <CalculationPage>
      <PlateTabs label={t("vibration.input.title")} input={input} onStiffeners={(stiffeners) => patch({ stiffeners })} mass>
        <PlateSizeFields input={input} onChange={patch} />
        <PlateSupportFields input={input} onChange={patch} />
      </PlateTabs>

      <div className="module-results">
        <PlateCheckList checks={checks} severity="error" />
        {/* The two reasons this module can refuse are worth telling apart
            in the UI too: an unsymmetric stack is not a broken input, it is
            a laminate this analysis cannot model - and the fix is one link
            away, where the D-matrix symmetry warning already points. */}
        {error && !blocked && (
          error.includes("symmetric laminate") ? (
            <p className="warning">
              <TriangleAlert size={14} /> {t("vibration.needsSymmetric")}{" "}
              <Link to={`/laminates/${laminateId}`}>{t("buckling.symmetryWarning.link")}</Link>
            </p>
          ) : (
            <p className="error">{t("vibration.error", { message: error })}</p>
          )
        )}
        {loadableState.state === "loading" && <p className="hint">{t("results.computing")}</p>}

        {summary && !blocked && modes && modes.length > 0 && (
          <Panel
            title={
              <>
                {t("vibration.shape.title")}
                <Info about={t("plates.view")}>
                  <p>{t("vibration.intro")}</p>
                  <p>{t("vibration.shape.hint")}</p>
                  <p>{t("buckling.plate3d.hint")}</p>
                </Info>
              </>
            }
            tools={
              modes.length > 1 && (
                <TableActions table={() => vibrationModesTable(modes.map((m) => m.frequency), t)} name="eigenfrequenzen" />
              )
            }
          >
            <PlateCheckList checks={checks} severity="warning" />
            {summary.symmetryWarning && (
              <p className="warning">
                <TriangleAlert size={14} /> {t("buckling.symmetryWarning")}{" "}
                <Link to={`/laminates/${laminateId}`}>{t("buckling.symmetryWarning.link")}</Link>
              </p>
            )}
            <div className="grid shape-and-list">
              <VibrationShapeView laminateId={laminateId} />
              {modes.length > 1 && (
                <div className="chart">
                  <div className="chart-title">
                    {t("plates.frequencies")}
                    <Info about={t("plates.frequencies")}>
                      <p>{t("vibration.modes.hint")}</p>
                    </Info>
                  </div>
                  {/* Rows double as a mode picker, as on the buckling page. */}
                  <table className="chart-table selectable-rows">
                    <thead>
                      <tr>
                        <th>{t("vibration.modes.nr")}</th>
                        <th>f [Hz]</th>
                        <th>{t("vibration.modes.ratio")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {modes.map((mode, i) => (
                        <tr
                          key={i}
                          className={i === active ? "selected" : undefined}
                          aria-selected={i === active}
                          onClick={() => setSelected(i)}
                        >
                          <td>{i + 1}</td>
                          <td>{formatSignificant(mode.frequency, 5, locale)}</td>
                          <td>{formatSignificant(mode.frequency / modes[0].frequency, 3, locale)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
            <HowWasThisComputed
              {...howProps(vibrationFormula(summary.fundamentalFrequency, { m: input.m, n: input.n }, { t, locale }))}
            >
              <p className="hint">{t("vibration.how.hint", { m: input.m, n: input.n })}</p>
            </HowWasThisComputed>
          </Panel>
        )}
      </div>
    </CalculationPage>
  );
}
