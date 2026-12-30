import { useState } from "react";
import { useAtomValue, useSetAtom, useStore } from "jotai";
import { Calculator } from "lucide-react";
import type { PlyThicknessResult } from "../../lib/generated/PlyThicknessResult";
import { historyStep } from "../../lib/history";
import { formatSignificant } from "../../lib/numberFormat";
import type { MaterialDto } from "../../lib/types";
import { elamx } from "../../lib/wasm";
import { laminateConfigFamily, laminateIdsAtom } from "../../store/laminateAtoms";
import { materialsAtom } from "../../store/materialsAtoms";
import { fibresAtom, matricesAtom, recomputeMicromechanicsAtom } from "../../store/micromechanicsAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { ResultValue, ResultValues } from "../CalculationPage";
import { Quantity } from "../Quantity";
import { QuantityDisplay } from "../QuantityDisplay";
import { SafeNumberInput } from "../SafeNumberInput";
import { useFollowing } from "../useFollowing";
import { Failure, Field, Label, Notes } from "./common";
import { DetailDialog } from "./DetailDialog";
import { FieldSelect } from "../Field";

/** What most datasheets of prepregs start from. */
const START = { weight: 200, resin: 0.35, phi: 0.6 };

/** Thickness and fibre volume fraction of a ply from the weight of its fibres. */
export function PlyThicknessDialog({ material, onClose }: { material: MaterialDto; onClose: () => void }) {
  const t = useDetailT();
  const locale = useLocale();
  const store = useStore();
  const setMaterials = useSetAtom(materialsAtom);
  const recompute = useSetAtom(recomputeMicromechanicsAtom);
  const fibre = useAtomValue(fibresAtom).find((f) => f.id === material.micro?.fibre_id);
  const matrix = useAtomValue(matricesAtom).find((m) => m.id === material.micro?.matrix_id);
  const laminates = useAtomValue(laminateIdsAtom)
    .map((id) => ({ id, config: store.get(laminateConfigFamily(id)) }))
    .filter(({ config }) => config.layers.some((l) => l.materialId === material.id));
  const [weight, setWeight] = useState(START.weight);
  const [given, setGiven] = useState<"resin_content" | "phi">("resin_content");
  const [shares, setShares] = useState({ resin_content: START.resin, phi: material.micro?.phi ?? START.phi });
  const [fibreDensity, setFibreDensity] = useState(fibre?.rho ?? 0);
  const [matrixDensity, setMatrixDensity] = useState(matrix?.rho ?? 0);
  const [laminateId, setLaminateId] = useState(laminates[0]?.id ?? "");

  const request =
    fibreDensity > 0 && matrixDensity > 0
      ? JSON.stringify({
          input: { areal_weight: weight, content: { given, value: shares[given] }, fibre_density: fibreDensity, matrix_density: matrixDensity },
        })
      : null;
  const { key, value, error } = useFollowing(request, async () => JSON.parse(await elamx.compute_ply_thickness(request!)) as PlyThicknessResult);
  const failed = request !== null && key === request && error !== null ? (error instanceof Error ? error.message : String(error)) : null;
  const result = request !== null && key === request && !failed ? value : null;

  const takeThickness = () => {
    if (!result) return;
    historyStep(t("plyThickness.takethickness.title"), () =>
      store.set(laminateConfigFamily(laminateId), (c) => ({
        ...c,
        layers: c.layers.map((l) => (l.materialId === material.id ? { ...l, thickness: result.thickness } : l)),
      })),
    );
    onClose();
  };
  const takePhi = () => {
    if (!result) return;
    historyStep(t("plyThickness.takephi.title"), () =>
      setMaterials((all) => all.map((m) => (m.id === material.id && m.micro ? { ...m, micro: { ...m.micro, phi: result.phi } } : m))),
    );
    void recompute();
    onClose();
  };

  return (
    <DetailDialog title={t("plyThickness.title")} icon={Calculator} onClose={onClose}>
      <div className="calc-fields">
        <Field label={t("field.areal_weight")}>
          <SafeNumberInput min={0} value={weight} unit="g/m²" onChange={setWeight} />
        </Field>
        <Field label={t("plyThickness.given")}>
          <FieldSelect value={given} onChange={(e) => setGiven(e.target.value as typeof given)}>
            <option value="resin_content">{t("plyThickness.mode.false")}</option>
            <option value="phi">{t("plyThickness.mode.true")}</option>
          </FieldSelect>
        </Field>
        <Field label={t(given === "phi" ? "plyThickness.phi" : "plyThickness.resin")}>
          <SafeNumberInput min={0} max={1} value={shares[given]} onChange={(share) => setShares((s) => ({ ...s, [given]: share }))} />
        </Field>
        <Field label={t("field.fibre_density")}>
          <Quantity category="density" min={0} value={fibreDensity} onChange={setFibreDensity} />
        </Field>
        <Field label={t("field.matrix_density")}>
          <Quantity category="density" min={0} value={matrixDensity} onChange={setMatrixDensity} />
        </Field>
      </div>
      {request === null && <p className="hint details-incomplete">{t("plyThickness.missing")}</p>}
      {failed && <Failure thrown={failed} />}
      {result && (
        <>
          <ResultValues>
            <ResultValue label={t("plyThickness.thickness")}>
              <QuantityDisplay category="thickness" value={result.thickness} />
            </ResultValue>
            <ResultValue label={<Label text={t("plyThickness.phi")} />}>{formatSignificant(result.phi, 4, locale)}</ResultValue>
            <ResultValue label={t("plyThickness.resin")}>{formatSignificant(result.resin_content, 4, locale)}</ResultValue>
            <ResultValue label={t("plyThickness.density")}>
              <QuantityDisplay category="density" value={result.density} />
            </ResultValue>
          </ResultValues>
          <Notes notes={result.notes} />
          {laminates.length > 0 && (
            <div className="calc-fields">
              <Field label={t("plyThickness.laminate")} className="full">
                <FieldSelect value={laminateId} onChange={(e) => setLaminateId(e.target.value)}>
                  {laminates.map(({ id, config }) => (
                    <option key={id} value={id}>
                      {config.name}
                    </option>
                  ))}
                </FieldSelect>
              </Field>
            </div>
          )}
          <div className="details-actions">
            {laminates.length > 0 && (
              <button type="button" onClick={takeThickness}>
                {t("plyThickness.takethickness.for", { name: material.name })}
              </button>
            )}
            {material.micro && (
              <button type="button" onClick={takePhi}>
                {t("plyThickness.takephi.for", { name: material.name })}
              </button>
            )}
          </div>
        </>
      )}
    </DetailDialog>
  );
}
