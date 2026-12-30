import { Info } from "./Info";
import { BASIS_KEYS, originOf } from "../lib/materialOrigin";
import type { CatalogBasis } from "../lib/materialCatalog";
import type { MaterialDto } from "../lib/types";
import { useT } from "../i18n";

/** Source, strength basis and test condition of a set of values. */
export function OriginList({
  source,
  basis,
  condition,
  className,
}: {
  source: string;
  basis: CatalogBasis;
  condition: string;
  className?: string;
}) {
  const t = useT();
  return (
    <dl className={className}>
      <dt>{t("materialPage.basis")}</dt>
      <dd>
        {t(BASIS_KEYS[basis])} <Info about={t("materialPage.basis")}>{t("materialPage.basis.hint")}</Info>
      </dd>
      <dt>{t("materialPage.condition")}</dt>
      <dd>
        {condition || t("materialPage.notStated")}{" "}
        <Info about={t("materialPage.condition")}>{t("materialPage.condition.hint")}</Info>
      </dd>
      <dt>{t("materialPage.source")}</dt>
      <dd>{source || t("materialPage.notStated")}</dd>
    </dl>
  );
}

export function MaterialOrigin({ material }: { material: MaterialDto }) {
  const t = useT();
  const origin = originOf(material);
  return (
    <section className="panel material-origin">
      <h2>{t("materialPage.origin")}</h2>
      {origin ? (
        <>
          <p className="hint">
            {origin.entry
              ? t("materialPage.origin.match", { name: origin.entry.name })
              : t("materialPage.origin.kept")}
          </p>
          <OriginList source={origin.source} basis={origin.basis} condition={origin.condition} />
        </>
      ) : (
        <p className="hint">{t("materialPage.origin.none")}</p>
      )}
    </section>
  );
}
