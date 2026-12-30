import { useT } from "../i18n";

/** In the place of a picture whose calculation gave no numbers. */
export function NoNumbers() {
  const t = useT();
  return <p className="hint">{t("strength.noNumbers")}</p>;
}
