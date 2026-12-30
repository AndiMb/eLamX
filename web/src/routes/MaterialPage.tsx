import { useEffect, useState, type ReactNode } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { Link, useParams } from "react-router-dom";
import { modulePath } from "../lib/moduleRegistry";
import { availableModules } from "../modules";
import { Calculator, Diamond } from "lucide-react";
import { lastMaterialAtom, materialsAtom } from "../store/materialsAtoms";
import { filledCriteriaAtom } from "../store/projectAtoms";
import {
  criterionName,
  MAX_STRAIN_KEYS,
  MICRO_PROPERTIES,
  TSAI_WU_KEYS,
  PUCK_KEYS,
  FMC_KEYS,
  ROTEM_KEYS,
  DEFAULT_ADDITIONAL_VALUES,
  ZTL_KEYS,
  ABAQUS_TSAI_WU_KEYS,
  AUTODESK_TSAI_WU_KEYS,
  AUTODESK_HASHIN_KEYS,
  LS_DYNA_KEYS,
  type MaterialDto,
} from "../lib/types";
import { Field } from "../components/Field";
import { Quantity } from "../components/Quantity";
import { SafeNumberInput } from "../components/SafeNumberInput";
import { BackLink } from "../components/BackLink";
import { useT, type MessageKey } from "../i18n";
import { MicroMechanicsFields, MicroModel } from "../components/MicroMechanicsPanel";
import { MaterialOrigin } from "../components/MaterialOrigin";
import { CheckSummary, Property, PropertyList } from "../components/PropertyList";
import { Info } from "../components/Info";
import { Sym } from "../components/Sym";
import { materialChecks } from "../lib/materialChecks";
import type { QuantityCategory } from "../lib/units";
import { lazyPage } from "../lib/lazyPage";

const PlyThicknessDialog = lazyPage(() => import("../components/details/PlyThicknessDialog").then((m) => m.PlyThicknessDialog), true);

/** Strengths between the plies, for shear from transverse forces and for
 *  corners. They stand with the further values, as in the file. */
const INTERLAMINAR = [
  { key: "interlaminar.r13", sub: "13", name: "materialPage.r13" },
  { key: "interlaminar.r23", sub: "23", name: "materialPage.r23" },
  { key: "interlaminar.r33t", sub: "33,t", name: "materialPage.r33t" },
] as const;

type PropertyKey =
  | "rho"
  | "e_par"
  | "e_nor"
  | "nue12"
  | "g"
  | "g13"
  | "g23"
  | "alpha_t_par"
  | "alpha_t_nor"
  | "beta_par"
  | "beta_nor"
  | "r_par_ten"
  | "r_par_com"
  | "r_nor_ten"
  | "r_nor_com"
  | "r_shear";

interface PropertySpec {
  name: MessageKey;
  symbol: ReactNode;
  category: QuantityCategory;
  signed?: boolean;
  /** The model that computes it on a micromechanic ply, and its plain symbol. */
  model?: [(typeof MICRO_PROPERTIES)[number]["model"], string];
}

function Strength({ direction, sense }: { direction: string; sense: "tension" | "compression" }) {
  const t = useT();
  return <Sym base="R" sub={`${direction},${t(`material.sym.${sense}`)}`} />;
}

const PROPERTIES: Record<PropertyKey, PropertySpec> = {
  rho: { name: "materialPage.density", symbol: "ρ", category: "density", model: ["rho_model", "ρ"] },
  e_par: { name: "materialPage.ePar", symbol: <Sym base="E" sub="∥" />, category: "stiffness", model: ["e_par_model", "E∥"] },
  e_nor: { name: "materialPage.eNor", symbol: <Sym base="E" sub="⊥" />, category: "stiffness", model: ["e_nor_model", "E⊥"] },
  nue12: { name: "materialPage.nue", symbol: <Sym base="ν" sub="∥⊥" />, category: "poissonRatio", model: ["nue12_model", "ν∥⊥"] },
  g: { name: "materialPage.g", symbol: <Sym base="G" sub="∥⊥" />, category: "stiffness", model: ["g_model", "G∥⊥"] },
  g13: { name: "materialPage.g13", symbol: <Sym base="G" sub="T,∥⊥" />, category: "stiffness" },
  g23: { name: "materialPage.g23", symbol: <Sym base="G" sub="T,⊥⊥" />, category: "stiffness" },
  alpha_t_par: { name: "materialPage.alphaPar", symbol: <Sym base="α" sub="T,∥" />, category: "thermalExpansion", signed: true },
  alpha_t_nor: { name: "materialPage.alphaNor", symbol: <Sym base="α" sub="T,⊥" />, category: "thermalExpansion", signed: true },
  beta_par: { name: "materialPage.betaPar", symbol: <Sym base="β" sub="∥" />, category: "hygralExpansion", signed: true },
  beta_nor: { name: "materialPage.betaNor", symbol: <Sym base="β" sub="⊥" />, category: "hygralExpansion", signed: true },
  r_par_ten: { name: "materialPage.rParTen", symbol: <Strength direction="∥" sense="tension" />, category: "stress" },
  r_par_com: { name: "materialPage.rParCom", symbol: <Strength direction="∥" sense="compression" />, category: "stress" },
  r_nor_ten: { name: "materialPage.rNorTen", symbol: <Strength direction="⊥" sense="tension" />, category: "stress" },
  r_nor_com: { name: "materialPage.rNorCom", symbol: <Strength direction="⊥" sense="compression" />, category: "stress" },
  r_shear: { name: "materialPage.rShear", symbol: <Sym base="R" sub="∥⊥" />, category: "stress" },
};

export function MaterialPage() {
  const t = useT();
  const { materialId } = useParams<{ materialId: string }>();
  const [materials, setMaterials] = useAtom(materialsAtom);
  const material = materials.find((m) => m.id === materialId);
  const filled = useAtomValue(filledCriteriaAtom)[material?.name ?? ""];
  const [thickness, setThickness] = useState(false);
  // As it was on opening the page: a value typed or taken back must not open
  // or close it under the field.
  const [interlaminar] = useState(() => INTERLAMINAR.some(({ key }) => (material?.additional_values[key] ?? 0) > 0));
  const setLast = useSetAtom(lastMaterialAtom);
  useEffect(() => setLast(materialId ?? null), [materialId, setLast]);

  if (!material) {
    return <p className="empty-note">{t("material.notFound")}</p>;
  }

  const update = (key: keyof MaterialDto, value: number) => {
    setMaterials((ms) => ms.map((m) => (m.id === material.id ? { ...m, [key]: value } : m)));
  };

  const updateName = (name: string) => {
    setMaterials((ms) => ms.map((m) => (m.id === material.id ? { ...m, name } : m)));
  };

  // A property a micromechanical model drives is shown, not offered: typing
  // into it would be overwritten by the next recompute, which is the kind of
  // field that makes a reader distrust the whole page. `manual` is a model
  // choice too, and means exactly "leave this one editable".
  const predicted = (property: keyof MaterialDto) => {
    const micro = material.micro;
    if (!micro) return false;
    const entry = MICRO_PROPERTIES.find((p) => p.property === property);
    return entry !== undefined && micro[entry.model] !== "manual";
  };

  const checks = materialChecks(material);
  const property = (key: PropertyKey) => {
    const { name, symbol, category, signed, model } = PROPERTIES[key];
    return (
      <Property
        key={key}
        name={t(name)}
        symbol={symbol}
        category={category}
        signed={signed}
        value={material[key]}
        onChange={predicted(key) ? undefined : (v) => update(key, v)}
        check={checks.find((c) => c.field === key)}
        model={model && <MicroModel material={material} model={model[0]} symbol={model[1]} />}
      />
    );
  };

  const updateAdditionalValue = (key: string, value: number) => {
    setMaterials((ms) =>
      ms.map((m) => (m.id === material.id ? { ...m, additional_values: { ...m.additional_values, [key]: value } } : m)),
    );
  };

  /** 0 says "not known", as does a value that is not there: it goes back to
   *  that, and leaves nothing in the file. */
  const updateInterlaminar = (key: string, value: number) => {
    if (value !== 0) return updateAdditionalValue(key, value);
    setMaterials((ms) =>
      ms.map((m) => {
        if (m.id !== material.id) return m;
        const { [key]: _, ...rest } = m.additional_values;
        return { ...m, additional_values: rest };
      }),
    );
  };

  return (
    <>
      <BackLink to="/" label={t("tree.title")} />
      {/* As on the laminate page: the visible hierarchy starts at h2, so the
          page's own name is the h1 for heading navigation. */}
      <h1 className="visually-hidden">{material.name}</h1>

      <CheckSummary checks={checks} />

      {/* The groups, names and order of eLamX's property window. */}
      <div className="dash material-page">
      <section className="panel span-6">
        <h2>
          <Diamond size={16} strokeWidth={1.75} />
          {t("materialPage.general")}
        </h2>
        <PropertyList>
          <div className="property">
            <label className="property-row text">
              <span className="property-name">{t("common.name")}</span>
              <input className="property-text" type="text" value={material.name} onChange={(e) => updateName(e.target.value)} />
            </label>
          </div>
          {property("rho")}
          <MicroMechanicsFields material={material} />
        </PropertyList>
        <button type="button" className="ply-thickness-button" onClick={() => setThickness(true)}>
          <Calculator size={16} aria-hidden="true" /> {t("materialPage.plyThickness")}
        </button>
        {thickness && <PlyThicknessDialog material={material} onClose={() => setThickness(false)} />}
      </section>

      <section className="panel span-6">
        <h2>
          {t("materialPage.stiffness")}
          <Info about={t("materialPage.nue")}>{t("materialPage.nue.hint")}</Info>
        </h2>
        <PropertyList>
          {(["e_par", "e_nor", "nue12", "g"] as const).map(property)}
          {/* Zero in everything that comes from the database: no reason to
              show two empty values to everybody. */}
          <details className="property-more">
            <summary>{t("materialPage.transverse")}</summary>
            <p className="hint">{t("materialPage.transverse.hint")}</p>
            {(["g13", "g23"] as const).map(property)}
          </details>
        </PropertyList>
      </section>

      <section className="panel span-6">
        <h2>
          {t("materialPage.hygrothermal")}
          <Info about={t("materialPage.hygrothermal")}>{t("material.hygrothermal.hint")}</Info>
        </h2>
        <PropertyList>{(["alpha_t_par", "alpha_t_nor", "beta_par", "beta_nor"] as const).map(property)}</PropertyList>
      </section>

      <section className="panel span-6">
        <h2>
          {t("materialPage.strength")}
          <Info about={t("materialPage.strength")}>{t("materialPage.strength.hint")}</Info>
        </h2>
        <PropertyList>
          {(["r_par_ten", "r_par_com", "r_nor_ten", "r_nor_com", "r_shear"] as const).map(property)}
          <details className="property-more" open={interlaminar}>
            <summary>{t("materialPage.interlaminar")}</summary>
            <p className="hint">{t("materialPage.interlaminar.hint")}</p>
            {INTERLAMINAR.map(({ key, sub, name }) => (
              <Property
                key={key}
                name={t(name)}
                symbol={<Sym base="R" sub={sub} />}
                category="stress"
                value={material.additional_values[key] ?? 0}
                onChange={(v) => updateInterlaminar(key, v)}
              />
            ))}
          </details>
        </PropertyList>
      </section>

      <MaterialOrigin material={material} />

      <section className="panel">
        <h2>{t("materialPage.additional")}</h2>
        <p className="hint">{t("material.criterionParams.hint")}</p>
        {filled && <p className="hint">{t("material.criterionParams.defaults", { criteria: filled.map((id) => criterionName(id, t)).join(", ") })}</p>}
        <div className="criterion-params-list">

        <details className="criterion-params">
          <summary>{t("criterion.max_strain")}</summary>
          <div className="field-grid">
            <Field label={<>&epsilon;<sub>x,{t("material.sym.critical")}</sub></>}>
              <Quantity
                category="strain"
                value={material.additional_values[MAX_STRAIN_KEYS.epsX] ?? 0}
                onChange={(v) => updateAdditionalValue(MAX_STRAIN_KEYS.epsX, v)}
              />
            </Field>
            <Field label={<>&epsilon;<sub>y,{t("material.sym.critical")}</sub></>}>
              <Quantity
                category="strain"
                value={material.additional_values[MAX_STRAIN_KEYS.epsY] ?? 0}
                onChange={(v) => updateAdditionalValue(MAX_STRAIN_KEYS.epsY, v)}
              />
            </Field>
            <Field label={<>&gamma;<sub>xy,{t("material.sym.critical")}</sub></>}>
              <Quantity
                category="strain"
                value={material.additional_values[MAX_STRAIN_KEYS.gammaXy] ?? 0}
                onChange={(v) => updateAdditionalValue(MAX_STRAIN_KEYS.gammaXy, v)}
              />
            </Field>
            <label>
              <input
                type="checkbox"
                checked={(material.additional_values[MAX_STRAIN_KEYS.globalLocal] ?? 0) > 0.5}
                onChange={(e) => updateAdditionalValue(MAX_STRAIN_KEYS.globalLocal, e.target.checked ? 1 : 0)}
              />
              {t("material.maxStrain.useGlobal")}
            </label>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.tsai_wu")}</summary>
          <div className="field-grid">
            <Field label={<>F<sub>12</sub> <sup>*</sup></>}>
              <SafeNumberInput signed
                value={material.additional_values[TSAI_WU_KEYS.f12Star] ?? 0}
                onChange={(v) => updateAdditionalValue(TSAI_WU_KEYS.f12Star, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.puck")}</summary>
          <div className="field-grid">
            <Field label={<>p<sub>&perp;&#8741;</sub></>}>
              <SafeNumberInput
                value={material.additional_values[PUCK_KEYS.pSpd] ?? 0}
                onChange={(v) => updateAdditionalValue(PUCK_KEYS.pSpd, v)}
              />
            </Field>
            <Field label={<>p<sub>&perp;&perp;</sub></>}>
              <SafeNumberInput
                value={material.additional_values[PUCK_KEYS.pSpz] ?? 0}
                onChange={(v) => updateAdditionalValue(PUCK_KEYS.pSpz, v)}
              />
            </Field>
            <Field label={<>a<sub>0</sub></>}>
              <SafeNumberInput
                value={material.additional_values[PUCK_KEYS.a0] ?? 0}
                onChange={(v) => updateAdditionalValue(PUCK_KEYS.a0, v)}
              />
            </Field>
            <Field label={<>&lambda;<sub>min</sub></>}>
              <SafeNumberInput
                value={material.additional_values[PUCK_KEYS.lambdaMin] ?? 0}
                onChange={(v) => updateAdditionalValue(PUCK_KEYS.lambdaMin, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.rotem")}</summary>
          <div className="field-grid">
            <Field label={<>E<sub>m</sub></>}>
              <SafeNumberInput
                value={material.additional_values[ROTEM_KEYS.em] ?? DEFAULT_ADDITIONAL_VALUES[ROTEM_KEYS.em]}
                onChange={(v) => updateAdditionalValue(ROTEM_KEYS.em, v)}
              />
            </Field>
            <Field label={<>R<sub>m,t</sub></>}>
              <SafeNumberInput
                value={material.additional_values[ROTEM_KEYS.rmt] ?? DEFAULT_ADDITIONAL_VALUES[ROTEM_KEYS.rmt]}
                onChange={(v) => updateAdditionalValue(ROTEM_KEYS.rmt, v)}
              />
            </Field>
            <Field label={<>R<sub>m,c</sub></>}>
              <SafeNumberInput
                value={material.additional_values[ROTEM_KEYS.rmc] ?? DEFAULT_ADDITIONAL_VALUES[ROTEM_KEYS.rmc]}
                onChange={(v) => updateAdditionalValue(ROTEM_KEYS.rmc, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.fmc")}</summary>
          <div className="field-grid">
            <Field label={<>&mu;<sub>&perp;&#8741;</sub></>}>
              <SafeNumberInput
                value={material.additional_values[FMC_KEYS.mueSp] ?? 0}
                onChange={(v) => updateAdditionalValue(FMC_KEYS.mueSp, v)}
              />
            </Field>
            <Field label="m">
              <SafeNumberInput
                value={material.additional_values[FMC_KEYS.m] ?? 0}
                onChange={(v) => updateAdditionalValue(FMC_KEYS.m, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.ztl")}</summary>
          <div className="field-grid">
            <Field label={<>F<sub>12</sub> <sup>*</sup></>}>
              <SafeNumberInput signed
                value={material.additional_values[ZTL_KEYS.f12Star] ?? 0}
                onChange={(v) => updateAdditionalValue(ZTL_KEYS.f12Star, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.abaqus_tsai_wu")}</summary>
          <div className="field-grid">
            <Field label={<>F<sub>12</sub> <sup>*</sup></>}>
              <SafeNumberInput signed
                value={material.additional_values[ABAQUS_TSAI_WU_KEYS.f12Star] ?? 0}
                onChange={(v) => updateAdditionalValue(ABAQUS_TSAI_WU_KEYS.f12Star, v)}
              />
            </Field>
            {/* Zero means no equibiaxial strength was measured, and then the
                F12* above decides the interaction term instead. */}
            <Field label={<>&sigma;<sub>biax</sub></>}>
              <SafeNumberInput
                value={material.additional_values[ABAQUS_TSAI_WU_KEYS.sigBiax] ?? 0}
                onChange={(v) => updateAdditionalValue(ABAQUS_TSAI_WU_KEYS.sigBiax, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.autodesk_tsai_wu")}</summary>
          <div className="field-grid">
            <Field label={<>F<sub>12</sub> <sup>*</sup></>}>
              <SafeNumberInput signed
                value={material.additional_values[AUTODESK_TSAI_WU_KEYS.f12Star] ?? 0}
                onChange={(v) => updateAdditionalValue(AUTODESK_TSAI_WU_KEYS.f12Star, v)}
              />
            </Field>
            <Field label={<>&sigma;<sub>biax</sub></>}>
              <SafeNumberInput
                value={material.additional_values[AUTODESK_TSAI_WU_KEYS.sigBiax] ?? 0}
                onChange={(v) => updateAdditionalValue(AUTODESK_TSAI_WU_KEYS.sigBiax, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.autodesk_hashin")}</summary>
          <div className="field-grid">
            <Field label="α">
              <SafeNumberInput
                value={material.additional_values[AUTODESK_HASHIN_KEYS.alpha] ?? 0}
                onChange={(v) => updateAdditionalValue(AUTODESK_HASHIN_KEYS.alpha, v)}
              />
            </Field>
            <Field label={<>R<sub>23</sub></>}>
              <SafeNumberInput
                value={material.additional_values[AUTODESK_HASHIN_KEYS.r23] ?? 0}
                onChange={(v) => updateAdditionalValue(AUTODESK_HASHIN_KEYS.r23, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.ls_dyna_chang_chang")}</summary>
          <div className="field-grid">
            <Field label="β">
              <SafeNumberInput
                value={material.additional_values[LS_DYNA_KEYS.changChangBeta] ?? 0}
                onChange={(v) => updateAdditionalValue(LS_DYNA_KEYS.changChangBeta, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.ls_dyna_tsai_wu")}</summary>
          <div className="field-grid">
            <Field label="β">
              <SafeNumberInput
                value={material.additional_values[LS_DYNA_KEYS.tsaiWuBeta] ?? 0}
                onChange={(v) => updateAdditionalValue(LS_DYNA_KEYS.tsaiWuBeta, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.ls_dyna_daimler_camanho")}</summary>
          <div className="field-grid">
            <Field label={<>G<sub>1c</sub></>}>
              <SafeNumberInput
                value={material.additional_values[LS_DYNA_KEYS.camanhoG1c] ?? 0}
                onChange={(v) => updateAdditionalValue(LS_DYNA_KEYS.camanhoG1c, v)}
              />
            </Field>
            <Field label={<>G<sub>2c</sub></>}>
              <SafeNumberInput
                value={material.additional_values[LS_DYNA_KEYS.camanhoG2c] ?? 0}
                onChange={(v) => updateAdditionalValue(LS_DYNA_KEYS.camanhoG2c, v)}
              />
            </Field>
          </div>
        </details>

        <details className="criterion-params">
          <summary>{t("criterion.ls_dyna_daimler_pinho")}</summary>
          <div className="field-grid">
            <Field label={<>&alpha;<sub>0</sub> [&deg;]</>}>
              <SafeNumberInput
                value={material.additional_values[LS_DYNA_KEYS.pinhoAlpha0] ?? 0}
                onChange={(v) => updateAdditionalValue(LS_DYNA_KEYS.pinhoAlpha0, v)}
              />
            </Field>
          </div>
        </details>
        </div>
      </section>

      {/* Modules that are about the MATERIAL rather than a laminate - the
          scope the registry gained for exactly this. */}
      <MaterialViews materialId={material.id} />
      </div>
    </>
  );
}

/** What can be looked at for a material alone. */
function MaterialViews({ materialId }: { materialId: string }) {
  const t = useT();
  return (
    <nav className="material-views" aria-label={t("calculation.views")}>
      {availableModules("material").map((mod) => {
        const Icon = mod.icon;
        return (
          <Link key={mod.id} to={modulePath(mod, materialId)}>
            <Icon size={16} aria-hidden="true" /> {t(mod.labelKey)}
          </Link>
        );
      })}
    </nav>
  );
}
