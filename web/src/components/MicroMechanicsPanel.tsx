import type { ReactNode } from "react";
import { useAtomValue, useSetAtom, useAtom } from "jotai";
import { Link } from "react-router-dom";
import { materialsAtom } from "../store/materialsAtoms";
import {
  fibresAtom,
  matricesAtom,
  recomputeMicromechanicsAtom,
} from "../store/micromechanicsAtoms";
import { defaultMicroMechanics } from "../lib/constants";
import {
  MICRO_MODELS,
  type MaterialDto,
  type MicroMechanicsDto,
  type MicroModelId,
  type MICRO_PROPERTIES,
} from "../lib/types";
import { Info } from "./Info";
import { CheckText } from "./PropertyList";
import { SafeNumberInput } from "./SafeNumberInput";
import { useT } from "../i18n";

// The "derive this ply from a fibre and a matrix" part of the material page.
//
// What it edits is the DEFINITION, never the numbers: the five properties it
// drives are rewritten by `recomputeMicromechanicsAtom` whenever anything here
// changes. That split is the original's own - eLamX stores the computed values
// on the material and asks the models again on every read - and it is what
// lets the rest of this app treat a micromechanic ply as an ordinary one.
//
// Fibre, matrix and volume fraction stand with the general properties, and
// each model beside the value it computes, as in eLamX's window. The models
// are offered per property because that is physical: all seven predict the
// density, the stiffness along the fibre and the Poisson's ratio with the same
// rule of mixtures, and differ only across the fibre and in shear.

function useMicro(material: MaterialDto) {
  const setMaterials = useSetAtom(materialsAtom);
  const recompute = useSetAtom(recomputeMicromechanicsAtom);
  const write = (next: MicroMechanicsDto | null) => {
    setMaterials((ms) => ms.map((m) => (m.id === material.id ? { ...m, micro: next } : m)));
    void recompute();
  };
  return {
    write,
    update: (patch: Partial<MicroMechanicsDto>) => material.micro && write({ ...material.micro, ...patch }),
  };
}

export function MicroMechanicsFields({ material }: { material: MaterialDto }) {
  const t = useT();
  const [fibres] = useAtom(fibresAtom);
  const matrices = useAtomValue(matricesAtom);
  const { write, update } = useMicro(material);

  const micro = material.micro;
  const canEnable = fibres.length > 0 && matrices.length > 0;
  const missingConstituent =
    micro !== null &&
    (!fibres.some((f) => f.id === micro.fibre_id) || !matrices.some((m) => m.id === micro.matrix_id));

  return (
    <>
      <div className="property">
        <div className="property-switch">
          <label className="property-switch">
            <input
              type="checkbox"
              checked={micro !== null}
              disabled={!canEnable && micro === null}
              onChange={(e) =>
                write(e.target.checked ? defaultMicroMechanics(fibres[0].id, matrices[0].id) : null)
              }
            />
            {t("micro.enable")}
          </label>
          <Info about={t("micro.title")}>
            <p>{t("micro.hint")}</p>
            <p>{t("materialPage.micro.about")}</p>
          </Info>
        </div>
        {!canEnable && micro === null && (
          <p className="hint">
            {t("materialPage.micro.fibreFirst")} <Link to="/">{t("nav.materials")}</Link>
          </p>
        )}
        {missingConstituent && <p className="error">{t("micro.missing")}</p>}
      </div>

      {micro && (
        <>
          <div className="property">
            <label className="property-row">
              <span className="property-name">{t("micro.phi")}</span>
              <span className="property-symbol">
                φ<sub>F</sub>
              </span>
              <SafeNumberInput value={micro.phi} onChange={(v) => update({ phi: v })} />
            </label>
            {!(micro.phi >= 0 && micro.phi <= 1) && (
              <CheckText check={{ field: "phi", level: "wrong", key: "materialPage.check.phi" }} />
            )}
          </div>
          <div className="property">
            <label className="property-row text">
              <span className="property-name">{t("micro.fibre")}</span>
              <select className="property-text" value={micro.fibre_id} onChange={(e) => update({ fibre_id: e.target.value })}>
                {fibres.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="property">
            <label className="property-row text">
              <span className="property-name">{t("micro.matrix")}</span>
              <select className="property-text" value={micro.matrix_id} onChange={(e) => update({ matrix_id: e.target.value })}>
                {matrices.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
        </>
      )}
    </>
  );
}

/** The model behind one computed property, or nothing on a typed-in ply. */
export function MicroModel({
  material,
  model,
  symbol,
}: {
  material: MaterialDto;
  model: (typeof MICRO_PROPERTIES)[number]["model"];
  symbol: string;
}): ReactNode {
  const t = useT();
  const { update } = useMicro(material);
  if (!material.micro) return null;
  return (
    <div className="property-model">
      <label className="property-row choice">
        <span className="property-name">{t("materialPage.model", { symbol })}</span>
        <select
          value={material.micro[model] as MicroModelId}
          onChange={(e) => update({ [model]: e.target.value as MicroModelId })}
        >
          {MICRO_MODELS.map((m) => (
            <option key={m.id} value={m.id}>
              {t(m.labelKey)}
            </option>
          ))}
        </select>
      </label>
      {model === "rho_model" && <p className="hint">{t("micro.rhoModel.hint")}</p>}
    </div>
  );
}
