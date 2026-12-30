import { useAtomValue } from "jotai";
import { formatConfigFamily } from "../store/formatAtoms";
import { CATEGORY_DEFINITIONS, unitLabel, type QuantityCategory } from "../lib/units";
import { formatNumber } from "../lib/numberFormat";
import { useLocale, useT } from "../i18n";
import { NumberInput, type NumberInputProps } from "./NumberInput";

/** A number in the unit and with the decimals the user chose for its kind;
 *  with all its digits while it is edited. `value`, `min` and `max` are
 *  canonical (the unit the Rust core expects), never the display unit. */
export function Quantity({ category, ...props }: NumberInputProps & { category: QuantityCategory }) {
  const t = useT();
  const locale = useLocale();
  const def = CATEGORY_DEFINITIONS[category];
  const format = useAtomValue(formatConfigFamily(category));
  const unit = def.units?.find((u) => u.id === format.unitId) ?? null;
  const toDisplay = (canonical: number) => (unit ? unit.fromCanonical(canonical) : canonical);

  return (
    <NumberInput
      {...props}
      framed
      unit={unit ? unitLabel(unit, t) : undefined}
      toDisplay={toDisplay}
      fromDisplay={(typed) => (unit ? unit.toCanonical(typed) : typed)}
      resting={(v) => formatNumber(toDisplay(v), format, locale)}
    />
  );
}
