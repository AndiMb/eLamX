import type { ReactNode } from "react";
import { useAtom, useAtomValue } from "jotai";
import { useParams } from "react-router-dom";
import { Spline, Droplet } from "lucide-react";
import { fibresAtom, matricesAtom, dependentMaterialsAtom } from "../store/micromechanicsAtoms";
import { CheckSummary, Property, PropertyList } from "../components/PropertyList";
import { Info } from "../components/Info";
import { Sym } from "../components/Sym";
import { BackLink } from "../components/BackLink";
import { useT, type MessageKey } from "../i18n";
import { fibreChecks, matrixChecks } from "../lib/materialChecks";
import type { QuantityCategory } from "../lib/units";
import type { FibreDto, MatrixMaterialDto } from "../lib/types";

// The fibre and the matrix pages.
//
// One file for both because they are the same page with a different list of
// numbers, and because what makes them worth having is identical: a fibre is
// not a ply material, so it has no laminate, no modules and no results - only
// properties, and the list of materials that were built from it.
//
// The matrix has no shear modulus to edit. eLamX's `Matrix.setG` throws
// outright and its `getG()` returns E / (2 (1 + nu)); the value is shown read
// only, because a number that decides a ply's shear stiffness should not be
// invisible just because it is not typed in.

export function FibrePage() {
  const t = useT();
  const { fibreId } = useParams<{ fibreId: string }>();
  const [fibres, setFibres] = useAtom(fibresAtom);
  const fibre = fibres.find((f) => f.id === fibreId);

  if (!fibre) return <p className="empty-note">{t("fibre.notFound")}</p>;

  const update = (key: keyof FibreDto, value: number) =>
    setFibres((list) => list.map((f) => (f.id === fibre.id ? { ...f, [key]: value } : f)));
  const rename = (name: string) =>
    setFibres((list) => list.map((f) => (f.id === fibre.id ? { ...f, name } : f)));

  const checks = fibreChecks(fibre);
  const row = (
    key: Exclude<keyof typeof fibre, "id" | "name">,
    name: MessageKey,
    symbol: ReactNode,
    category: QuantityCategory,
    signed?: boolean,
  ) => (
    <Property
      name={t(name)}
      symbol={symbol}
      category={category}
      signed={signed}
      value={fibre[key]}
      onChange={(v) => update(key, v)}
      check={checks.find((c) => c.field === key)}
    />
  );

  return (
    <>
      <BackLink to="/" label={t("tree.title")} />
      <h1 className="visually-hidden">{fibre.name}</h1>
      <CheckSummary checks={checks} />

      <section className="panel">
        <h2>
          <Spline size={16} strokeWidth={1.75} />
          {t("fibre.properties")}
          <Info about={t("fibre.properties")}>{t("fibre.hint")}</Info>
        </h2>
        <div className="constituent-groups">
          <Group title={t("materialPage.general")}>
            <NameRow value={fibre.name} onChange={rename} />
            {row("rho", "materialPage.density", "ρ", "density")}
          </Group>
          <Group title={t("materialPage.stiffness")}>
            {row("e_par", "materialPage.ePar", <Sym base="E" sub="∥" />, "stiffness")}
            {row("e_nor", "materialPage.eNor", <Sym base="E" sub="⊥" />, "stiffness")}
            {row("nue12", "materialPage.nue", <Sym base="ν" sub="∥⊥" />, "poissonRatio")}
            {row("g", "materialPage.g", <Sym base="G" sub="∥⊥" />, "stiffness")}
          </Group>
          <Group title={t("materialPage.hygrothermal")}>
            {row("alpha_t_par", "materialPage.alphaPar", <Sym base="α" sub="T,∥" />, "thermalExpansion", true)}
            {row("alpha_t_nor", "materialPage.alphaNor", <Sym base="α" sub="T,⊥" />, "thermalExpansion", true)}
            {row("beta_par", "materialPage.betaPar", <Sym base="β" sub="∥" />, "hygralExpansion", true)}
            {row("beta_nor", "materialPage.betaNor", <Sym base="β" sub="⊥" />, "hygralExpansion", true)}
          </Group>
        </div>
        <Dependents id={fibre.id} />
      </section>
    </>
  );
}

export function MatrixPage() {
  const t = useT();
  const { matrixId } = useParams<{ matrixId: string }>();
  const [matrices, setMatrices] = useAtom(matricesAtom);
  const matrix = matrices.find((m) => m.id === matrixId);

  if (!matrix) return <p className="empty-note">{t("matrix.notFound")}</p>;

  const update = (key: keyof MatrixMaterialDto, value: number) =>
    setMatrices((list) => list.map((m) => (m.id === matrix.id ? { ...m, [key]: value } : m)));
  const rename = (name: string) =>
    setMatrices((list) => list.map((m) => (m.id === matrix.id ? { ...m, name } : m)));

  const checks = matrixChecks(matrix);
  const row = (
    key: Exclude<keyof typeof matrix, "id" | "name">,
    name: MessageKey,
    symbol: ReactNode,
    category: QuantityCategory,
    signed?: boolean,
  ) => (
    <Property
      name={t(name)}
      symbol={symbol}
      category={category}
      signed={signed}
      value={matrix[key]}
      onChange={(v) => update(key, v)}
      check={checks.find((c) => c.field === key)}
    />
  );

  const g = matrix.e / (2 * (1 + matrix.nue));

  return (
    <>
      <BackLink to="/" label={t("tree.title")} />
      <h1 className="visually-hidden">{matrix.name}</h1>
      <CheckSummary checks={checks} />

      <section className="panel">
        <h2>
          <Droplet size={16} strokeWidth={1.75} />
          {t("matrix.properties")}
          <Info about={t("matrix.properties")}>{t("matrix.hint")}</Info>
        </h2>
        <div className="constituent-groups">
          <Group title={t("materialPage.general")}>
            <NameRow value={matrix.name} onChange={rename} />
            {row("rho", "materialPage.density", "ρ", "density")}
          </Group>
          <Group title={t("materialPage.stiffness")}>
            {row("e", "materialPage.e", "E", "stiffness")}
            {row("nue", "materialPage.nue", "ν", "poissonRatio")}
            <Property name={t("materialPage.g")} symbol="G" category="stiffness" value={g} />
            <p className="hint">G = E / (2 (1 + ν))</p>
          </Group>
          <Group title={t("materialPage.hygrothermal")}>
            {row("alpha", "materialPage.alpha", <Sym base="α" sub="T" />, "thermalExpansion", true)}
            {row("beta", "materialPage.beta", "β", "hygralExpansion", true)}
          </Group>
        </div>
        <Dependents id={matrix.id} />
      </section>
    </>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h3>{title}</h3>
      <PropertyList>{children}</PropertyList>
    </section>
  );
}

function NameRow({ value, onChange }: { value: string; onChange: (name: string) => void }) {
  const t = useT();
  return (
    <div className="property">
      <label className="property-row text">
        <span className="property-name">{t("common.name")}</span>
        <input className="property-text" type="text" value={value} onChange={(e) => onChange(e.target.value)} />
      </label>
    </div>
  );
}

/** Which ply materials this constituent feeds - the only consequence editing
 *  it has, and one a reader cannot see from the page otherwise. */
function Dependents({ id }: { id: string }) {
  const t = useT();
  const dependents = useAtomValue(dependentMaterialsAtom)(id);
  return (
    <p className="hint">
      {dependents.length === 0
        ? t("constituent.unused")
        : t("constituent.usedBy", {
            count: dependents.length,
            names: dependents.map((m) => m.name).join(", "),
          })}
    </p>
  );
}
