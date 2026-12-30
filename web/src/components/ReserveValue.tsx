import { QuantityDisplay } from "./QuantityDisplay";
import { useT } from "../i18n";

/** A reserve in a table, in words where there is none: a dash would leave
 *  open whether the ply was checked at all. */
export function ReserveValue({ value }: { value: number }) {
  const t = useT();
  if (Number.isNaN(value)) return <span className="muted">{t("strength.undetermined")}</span>;
  return <QuantityDisplay category="reserveFactor" value={value} />;
}
