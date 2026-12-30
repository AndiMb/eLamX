import { useAtom } from "jotai";
import { laminateConfigFamily } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { adoptFromCatalog } from "../lib/catalogImport";
import { sharedPlyProperties } from "../lib/layupEdit";
import { withPrimary } from "../lib/criteriaList";
import { historyStep } from "../lib/history";
import { MATERIAL_CATALOG } from "../lib/materialCatalog";
import { catalogName } from "../lib/materialOrigin";
import { formatSignificant } from "../lib/numberFormat";
import { CRITERIA, type CriterionId } from "../lib/types";
import type { LayerRow } from "../lib/constants";
import { Field } from "./Field";
import { Quantity } from "./Quantity";
import { useLocale, useT } from "../i18n";

const CATALOG = "catalog:";

/** What usually holds for the whole laminate - one material, one thickness,
 *  one criterion - set once instead of once per ply. The table below is for
 *  the exceptions. */
export function AllPlies({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const [config, setConfig] = useAtom(laminateConfigFamily(laminateId));
  const [materials, setMaterials] = useAtom(materialsAtom);
  if (config.layers.length === 0) return null;
  const shared = sharedPlyProperties(config.layers);

  const setAll = (change: (ply: LayerRow) => LayerRow) => setConfig((c) => ({ ...c, layers: c.layers.map(change) }));

  const setMaterial = (value: string) => {
    if (!value.startsWith(CATALOG)) {
      setAll((l) => ({ ...l, materialId: value }));
      return;
    }
    const [adopted] = adoptFromCatalog([MATERIAL_CATALOG[Number(value.slice(CATALOG.length))]], materials, (name, phi) =>
      t("catalog.nameWithPhi", { name, phi: formatSignificant(phi, 3, locale) }),
    );
    historyStep(t("history.label.material"), () => {
      setMaterials((ms) => [...ms, adopted]);
      setAll((l) => ({ ...l, materialId: adopted.id }));
    });
  };

  return (
    <fieldset className="all-plies">
      <legend>{t("allPlies.title")}</legend>
      <label className="all-plies-material">
        {t("layers.column.material")}
        <select value={shared.materialId ?? ""} onChange={(e) => setMaterial(e.target.value)}>
          {shared.materialId === null && <option value="">{t("allPlies.mixed")}</option>}
          <optgroup label={t("allPlies.project")}>
            {materials.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </optgroup>
          <optgroup label={t("allPlies.database")}>
            {MATERIAL_CATALOG.map((m, i) => (
              <option key={i} value={`${CATALOG}${i}`}>
                {m.phi > 0 ? `${catalogName(m)} (φ = ${formatSignificant(m.phi, 3, locale)} %)` : catalogName(m)}
              </option>
            ))}
          </optgroup>
        </select>
      </label>
      <Field label={t("layers.column.thickness")}>
        {shared.thickness === null ? (
          <button type="button" onClick={() => setAll((l) => ({ ...l, thickness: config.layers[0].thickness }))}>
            {t("allPlies.unify")}
          </button>
        ) : (
          <Quantity category="thickness" value={shared.thickness} onChange={(thickness) => setAll((l) => ({ ...l, thickness }))} />
        )}
      </Field>
      <label>
        {t("layers.column.criterion")}
        <select value={shared.criterionId ?? ""} onChange={(e) => setAll((l) => withPrimary(l, e.target.value as CriterionId))}>
          {shared.criterionId === null && <option value="">{t("allPlies.mixed")}</option>}
          {CRITERIA.map((c) => (
            <option key={c.id} value={c.id}>
              {t(c.labelKey)}
            </option>
          ))}
        </select>
      </label>
    </fieldset>
  );
}
