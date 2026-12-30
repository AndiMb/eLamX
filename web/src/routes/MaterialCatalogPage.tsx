import { useMemo, useState } from "react";
import { useAtom } from "jotai";
import { useNavigate } from "react-router-dom";
import { Check } from "lucide-react";
import { materialsAtom } from "../store/materialsAtoms";
import {
  MATERIAL_CATALOG,
  type CatalogBasis,
  type CatalogKind,
  type CatalogMaterial,
} from "../lib/materialCatalog";
import { adoptFromCatalog } from "../lib/catalogImport";
import { BASIS_KEYS, catalogName } from "../lib/materialOrigin";
import { OriginList } from "../components/MaterialOrigin";
import { BackLink } from "../components/BackLink";
import { Info } from "../components/Info";
import { Panel } from "../components/Panel";
import { QuantityDisplay } from "../components/QuantityDisplay";
import { Sym } from "../components/Sym";
import { formatSignificant } from "../lib/numberFormat";
import { useIsNarrow } from "../lib/useIsMobile";
import type { QuantityCategory } from "../lib/units";
import { useLocale, useT, type MessageKey } from "../i18n";
import "./MaterialCatalogPage.css";

// eLamX's bundled material catalogue, as a page to pick from.
//
// The original puts it behind Materials > Import as a modal: an outline view
// with a property sheet beside it. Here it is a route with the same two
// halves. A row says what tells one entry from the next - name, test
// condition, basis of the strengths and the main values - and choosing it
// shows everything the source gives, beside the list on a desktop and under
// the row on a phone. Ticking is a separate target, because reading an entry
// is not yet taking it.
//
// The numbers themselves come from `lib/materialCatalog.ts`, which is
// generated from the Java. Nothing is computed on this page.

const KIND_ORDER: CatalogKind[] = ["ud", "fabric", "ncf", "unknown"];
const BASIS_ORDER: CatalogBasis[] = ["mean", "A", "B", ""];
const CONDITIONS = [...new Set(MATERIAL_CATALOG.map((m) => m.condition))];
const KINDS = KIND_ORDER.filter((k) => MATERIAL_CATALOG.some((m) => m.kind === k));
const BASES = BASIS_ORDER.filter((b) => MATERIAL_CATALOG.some((m) => m.basis === b));
const NCAMP = MATERIAL_CATALOG.filter((m) => m.source.startsWith("NCAMP ")).length;

const VALUES: [keyof CatalogMaterial["properties"], MessageKey, string, string, QuantityCategory][] = [
  ["rho", "materialPage.density", "ρ", "", "density"],
  ["e_par", "materialPage.ePar", "E", "∥", "stiffness"],
  ["e_nor", "materialPage.eNor", "E", "⊥", "stiffness"],
  ["nue12", "materialPage.nue", "ν", "∥⊥", "poissonRatio"],
  ["g", "materialPage.g", "G", "∥⊥", "stiffness"],
  ["alpha_t_par", "materialPage.alphaPar", "α", "T,∥", "thermalExpansion"],
  ["alpha_t_nor", "materialPage.alphaNor", "α", "T,⊥", "thermalExpansion"],
  ["beta_par", "materialPage.betaPar", "β", "∥", "hygralExpansion"],
  ["beta_nor", "materialPage.betaNor", "β", "⊥", "hygralExpansion"],
  ["r_par_ten", "materialPage.rParTen", "R", "∥", "stress"],
  ["r_par_com", "materialPage.rParCom", "R", "∥", "stress"],
  ["r_nor_ten", "materialPage.rNorTen", "R", "⊥", "stress"],
  ["r_nor_com", "materialPage.rNorCom", "R", "⊥", "stress"],
  ["r_shear", "materialPage.rShear", "R", "∥⊥", "stress"],
];

function Entry({ entry }: { entry: CatalogMaterial }) {
  const t = useT();
  const locale = useLocale();
  const sense = (key: string) =>
    key.endsWith("_ten") ? `,${t("material.sym.tension")}` : key.endsWith("_com") ? `,${t("material.sym.compression")}` : "";
  return (
    <div className="catalog-entry">
      <h3>{entry.name}</h3>
      <OriginList className="catalog-source" source={entry.source} basis={entry.basis} condition={entry.condition} />
      <dl className="catalog-values">
        <dt>{t("materialPage.db.fibre")}</dt>
        <dd>
          {entry.fibreType} {entry.fibreName}
        </dd>
        <dt>{t("materialPage.db.matrix")}</dt>
        <dd>
          {entry.matrixType} {entry.matrixName}
        </dd>
        <dt>{t("catalog.kind")}</dt>
        <dd>{t(`catalog.kind.${entry.kind}`)}</dd>
        <dt>{t("micro.phi")}</dt>
        <dd>{entry.phi > 0 ? `${formatSignificant(entry.phi, 3, locale)} %` : t("materialPage.notStated")}</dd>
        {VALUES.map(([key, name, base, sub, category]) => (
          <div key={key} className="catalog-value">
            <dt>
              {t(name)} <Sym base={base} sub={sub + sense(key)} />
            </dt>
            {/* Zero is how the collection writes "the source gives none". */}
            <dd>
              {entry.properties[key] === 0 ? (
                <span className="catalog-none">{t("materialPage.notStated")}</span>
              ) : (
                <QuantityDisplay category={category} value={entry.properties[key]} />
              )}
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

export function MaterialCatalogPage() {
  const t = useT();
  const locale = useLocale();
  const navigate = useNavigate();
  const narrow = useIsNarrow();
  const [materials, setMaterials] = useAtom(materialsAtom);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<CatalogKind | "all">("all");
  const [condition, setCondition] = useState("all");
  const [basis, setBasis] = useState<CatalogBasis | "all">("all");
  const [picked, setPicked] = useState<Set<number>>(new Set());
  const [open, setOpen] = useState<number | null>(null);

  const rows = useMemo(() => {
    const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    return MATERIAL_CATALOG.map((material, index) => ({ material, index })).filter(({ material: m }) => {
      if (kind !== "all" && m.kind !== kind) return false;
      if (condition !== "all" && m.condition !== condition) return false;
      if (basis !== "all" && m.basis !== basis) return false;
      // Searching the whole descriptive line rather than the name alone:
      // "PEEK" is in the matrix type, "AS4" in the fibre name, and the user
      // does not know which field their word lives in.
      const text = `${m.name} ${m.fibreType} ${m.fibreName} ${m.matrixType} ${m.matrixName} ${m.source}`.toLowerCase();
      return words.every((word) => text.includes(word));
    });
  }, [query, kind, condition, basis]);

  const toggle = (index: number) => {
    setPicked((current) => {
      const next = new Set(current);
      if (!next.delete(index)) next.add(index);
      return next;
    });
  };

  const adopt = () => {
    const chosen = [...picked].sort((a, b) => a - b).map((i) => MATERIAL_CATALOG[i]);
    if (chosen.length === 0) return;
    const created = adoptFromCatalog(chosen, materials, (name, phi) =>
      t("catalog.nameWithPhi", { name, phi: formatSignificant(phi, 3, locale) }),
    );
    setMaterials((ms) => [...ms, ...created]);
    // One material: straight to its page, which is where the user was heading.
    // Several: back to the list, because there is no single page to land on.
    navigate(created.length === 1 ? `/materials/${created[0].id}` : "/");
  };

  // A dash, not a zero, for what the source does not give.
  const short = (value: number, digits = 4) => (value === 0 ? "–" : formatSignificant(value, digits, locale));
  const strength = <Sym base="R" sub={`∥,${t("material.sym.tension")}`} />;

  return (
    <>
      <BackLink to="/" label={t("tree.title")} />
      <Panel
        className="catalog"
        title={
          <>
            {t("materialPage.db.title")}
            <Info about={t("materialPage.db.title")}>
              <p>
                {t("materialPage.db.intro", {
                  count: MATERIAL_CATALOG.length,
                  literature: MATERIAL_CATALOG.length - NCAMP,
                  ncamp: NCAMP,
                })}
              </p>
              <p>{t("materialPage.basis.hint")}</p>
            </Info>
          </>
        }
      >
        <p className="hint">{t("materialPage.db.hint")}</p>
        <div className="field-grid">
          <label className="wide">
            <span className="field-label">{t("catalog.search")}</span>
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("materialPage.db.search")}
            />
          </label>
          <label>
            <span className="field-label">{t("materialPage.db.condition")}</span>
            <select value={condition} onChange={(e) => setCondition(e.target.value)}>
              <option value="all">{t("materialPage.db.condition.all")}</option>
              {CONDITIONS.map((c) => (
                <option key={c} value={c}>
                  {c || t("materialPage.notStated")}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="field-label">{t("materialPage.basis")}</span>
            <select value={basis} onChange={(e) => setBasis(e.target.value as CatalogBasis | "all")}>
              <option value="all">{t("materialPage.db.basis.all")}</option>
              {BASES.map((b) => (
                <option key={b} value={b}>
                  {t(BASIS_KEYS[b])}
                </option>
              ))}
            </select>
          </label>
          <label>
            <span className="field-label">{t("catalog.kind")}</span>
            <select value={kind} onChange={(e) => setKind(e.target.value as CatalogKind | "all")}>
              <option value="all">{t("catalog.kind.all")}</option>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(`catalog.kind.${k}`)}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="catalog-bar">
          <span className="hint">
            {t("materialPage.db.count", { shown: rows.length, count: MATERIAL_CATALOG.length })}
          </span>
          {picked.size > 0 && (
            <button type="button" onClick={() => setPicked(new Set())}>
              {t("materialPage.db.clear")}
            </button>
          )}
          <button type="button" className="btn-primary" onClick={adopt} disabled={picked.size === 0}>
            <Check size={16} aria-hidden="true" />{" "}
            {picked.size === 0 ? t("materialPage.db.adoptNone") : t("materialPage.db.adopt", { count: picked.size })}
          </button>
        </div>

        {rows.length === 0 ? (
          <p className="empty-note">{t("catalog.empty")}</p>
        ) : (
          <div className="catalog-split">
            <div className="catalog-list">
              <div className="catalog-head" aria-hidden="true">
                <span />
                <span>{t("catalog.column.name")}</span>
                <span className="number">φ</span>
                <span className="number">
                  <Sym base="E" sub="∥" />
                </span>
                <span className="number">
                  <Sym base="E" sub="⊥" />
                </span>
                <span className="number">{strength}</span>
              </div>
              <ul>
                {rows.map(({ material, index }) => (
                  <li key={index} className={picked.has(index) ? "picked" : undefined}>
                    <div className="catalog-row">
                      <label className="catalog-tick">
                        <input
                          type="checkbox"
                          checked={picked.has(index)}
                          onChange={() => toggle(index)}
                          aria-label={t("catalog.pick.aria", { name: catalogName(material) })}
                        />
                      </label>
                      <button
                        type="button"
                        className="catalog-open"
                        aria-expanded={open === index}
                        aria-label={t("materialPage.db.details", { name: catalogName(material) })}
                        onClick={() => setOpen(open === index ? null : index)}
                      >
                        <span className="catalog-name">
                          <strong>{material.name}</strong>
                          <small>
                            {[
                              material.condition || t("materialPage.notStated"),
                              material.basis && t(BASIS_KEYS[material.basis]),
                              material.kind !== "ud" && t(`catalog.kind.${material.kind}`),
                            ]
                              .filter(Boolean)
                              .join(" · ")}
                          </small>
                        </span>
                        <span className="number" data-label="φ">
                          {material.phi > 0 ? `${short(material.phi, 3)} %` : "–"}
                        </span>
                        <span className="number" data-label="E∥">
                          {short(material.properties.e_par)}
                        </span>
                        <span className="number" data-label="E⊥">
                          {short(material.properties.e_nor)}
                        </span>
                        <span className="number" data-label={`R∥,${t("material.sym.tension")}`}>
                          {short(material.properties.r_par_ten)}
                        </span>
                      </button>
                    </div>
                    {narrow && open === index && <Entry entry={material} />}
                  </li>
                ))}
              </ul>
            </div>
            {!narrow && (
              <aside className="catalog-side" aria-live="polite">
                {open === null ? (
                  <p className="hint">{t("materialPage.db.pickOne")}</p>
                ) : (
                  <Entry entry={MATERIAL_CATALOG[open]} />
                )}
              </aside>
            )}
          </div>
        )}
      </Panel>
    </>
  );
}
