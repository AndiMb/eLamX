import { useRef } from "react";
import { useAtomValue } from "jotai";
import { TriangleAlert, X } from "lucide-react";
import { layerContributionsFamily } from "../store/derivedAtoms";
import { knownReservesFamily } from "../store/knownReservesAtoms";
import { failureBodyKey, loadableFailureBodyFamily } from "../store/failureBodyAtoms";
import { layerStiffnessKey, loadableLayerStiffnessFamily } from "../store/layerStiffnessAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { CRITERIA, ISOTROPIC_CRITERIA, isIsotropic, type CriterionId } from "../lib/types";
import { formatScientific } from "../lib/numberFormat";
import { FailureBody3D, type StressMarker } from "./charts/FailureBody3D";
import { ReserveValue } from "./ReserveValue";
import { failureModeLabel, useLocale, useT } from "../i18n";
import { TableActions } from "./TableActions";
import { domTableModel } from "../lib/export/domTable";

// What the Java original showed when you opened a ply's failure view: the
// criterion's failure body, and the ply's own stress state sitting inside or
// outside it. The table above says "RF = 0.83"; this says which way the ply
// left the body, and how far.
export function LayerDetailPanel({
  laminateId,
  index,
  onClose,
}: {
  laminateId: string;
  /** Position in the EXPANDED stack, i.e. the index in layer_results. */
  index: number;
  onClose: () => void;
}) {
  const t = useT();
  const locale = useLocale();
  const stressTable = useRef<HTMLTableElement>(null);
  const results = useAtomValue(knownReservesFamily(laminateId))?.layers;
  const contributions = useAtomValue(layerContributionsFamily(laminateId));
  const materials = useAtomValue(materialsAtom);

  const result = results?.[index];
  const ply = contributions?.[index];
  const criterionId = ply?.criterion_id ?? null;

  // Hooks may not be conditional, so the body is requested with a key that is
  // only ever used when both halves are present.
  const key = failureBodyKey(ply?.material_id ?? "", criterionId ?? "");
  const body = useAtomValue(loadableFailureBodyFamily(key));
  const stiffness = useAtomValue(
    loadableLayerStiffnessFamily(layerStiffnessKey(ply?.material_id ?? "", ply?.angle_deg ?? 0)),
  );

  if (!result || !ply || !criterionId) return null;

  const material = materials.find((m) => m.id === ply.material_id);
  const criterionLabel = CRITERIA.find((c) => c.id === criterionId)?.labelKey;

  const markers: StressMarker[] = [
    {
      stress: result.sss_upper.stress,
      reserveFactor: result.rr_upper.minimal_reserve_factor,
      label: t("common.top"),
    },
    ...(result.middle
      ? [{ stress: result.middle.sss.stress, reserveFactor: result.middle.rr.minimal_reserve_factor, label: t("strength.middle.side") }]
      : []),
    {
      stress: result.sss_lower.stress,
      reserveFactor: result.rr_lower.minimal_reserve_factor,
      label: t("common.bottom"),
    },
    // Without a reserve the point would be drawn as one that holds.
  ].filter((marker) => !Number.isNaN(marker.reserveFactor));

  return (
    <section className="panel layer-detail">
      <h3>
        {t("layerDetail.title", { nr: result.layer_number })}
        <span className="layer-detail-tools">
        <TableActions
          table={() => (stressTable.current ? domTableModel(stressTable.current, t("layerDetail.title", { nr: result.layer_number })) : null)}
          name={`lage-${result.layer_number}`}
        />
        <button
          type="button"
          className="icon-button"
          onClick={onClose}
          title={t("layerDetail.close")}
          aria-label={t("layerDetail.close")}
        >
          <X size={16} />
        </button>
        </span>
      </h3>

      <p className="hint">
        {t("layerDetail.subtitle", {
          material: material?.name ?? ply.material_id,
          criterion: criterionLabel ? t(criterionLabel) : criterionId,
          angle: ply.angle_deg,
        })}
      </p>

      {/* Tresca and von Mises are yield criteria for a metal ply. eLamX warns
          with a dialog and computes anyway; this warns where the number is,
          which is the same statement in a place that does not interrupt. */}
      {ISOTROPIC_CRITERIA.includes(criterionId as CriterionId) &&
        material &&
        !isIsotropic(material) && (
          <p className="warning">
            <TriangleAlert size={14} />{" "}
            {t("criterion.isotropic.warning", {
              criterion: criterionLabel ? t(criterionLabel) : criterionId,
              material: material.name,
            })}
          </p>
        )}

      {/* The body is one criterion's at the full load; the reserve factors beside
          it have everything the ply is checked with. */}
      {(result.by_criterion.length > 1 ||
        [result.level_upper, result.level_lower].some((level) => level !== undefined && level !== 1)) && (
        <p className="hint">
          <TriangleAlert size={12} aria-hidden="true" /> {t("strength.firstCriterionOnly")}
        </p>
      )}

      {/* The body on the left, the numbers it is drawn from on the right -
          the stresses, and under them the ply's own stiffness, which used to
          sit folded away below while the right column stood empty. */}
      <div className="layer-detail-grid">
        <div>
          {body.state === "hasError" && (
            <p className="error">{t("layerDetail.error", { message: String(body.error) })}</p>
          )}
          {body.state === "loading" && <p className="hint">{t("results.computing")}</p>}
          {body.state === "hasData" && (
            <FailureBody3D
              bodies={[{ key: "ply", patches: body.data.patches }]}
              markers={markers}
            />
          )}
          <p className="hint">{t("layerDetail.hint")}</p>
        </div>

        <div>
          <table className="chart-table" ref={stressTable}>
            <thead>
              <tr>
                <th />
                <th>σ∥</th>
                <th>σ⊥</th>
                <th>τ</th>
                <th>{t("layerDetail.rf")}</th>
                <th>{t("layerResults.modeUpper")}</th>
              </tr>
            </thead>
            <tbody>
              {(
                [
                  ["common.top", result.sss_upper, result.rr_upper],
                  ...(result.middle ? [["strength.middle.side", result.middle.sss, result.middle.rr] as const] : []),
                  ["common.bottom", result.sss_lower, result.rr_lower],
                ] as const
              ).map(([labelKey, state, rf]) => (
                <tr key={labelKey} className={rf.minimal_reserve_factor < 1 ? "failed" : undefined}>
                  <th scope="row">{t(labelKey)}</th>
                  {state.stress.map((value, i) => (
                    <td key={i}>{formatScientific(value, 3, locale)}</td>
                  ))}
                  <td>
                    <ReserveValue value={rf.minimal_reserve_factor} />
                  </td>
                  <td>{failureModeLabel(locale, rf.failure_name) || "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {/* The ply's own stiffness, which the original shows in a dialog of its
              own off the layer. Four 3x3 matrices: stiffness and compliance, in the
              fibre system and in the laminate's. The interesting one is Q global -
              its 16 and 26 terms are zero at 0 and 90 degrees and nowhere else, and
              they are why an unbalanced stack twists when it is pulled. */}
          {stiffness.state === "hasData" && (
            <div className="layer-stiffness">
              <h4>{t("layerDetail.stiffness")}</h4>
              <div className="layer-stiffness-grid">
                {(
                  [
                    ["layerDetail.qLocal", stiffness.data.q_local, 1],
                    ["layerDetail.qGlobal", stiffness.data.q_global, 1],
                    ["layerDetail.sLocal", stiffness.data.s_local, 3],
                    ["layerDetail.sGlobal", stiffness.data.s_global, 3],
                  ] as const
                ).map(([labelKey, matrix, digits]) => (
                  <div key={labelKey}>
                    <h5>{t(labelKey)}</h5>
                    <table className="chart-table">
                      <tbody>
                        {matrix.map((row, i) => (
                          <tr key={i}>
                            {row.map((value, j) => (
                              <td key={j}>{formatScientific(value, digits + 2, locale)}</td>
                            ))}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </section>
  );
}
