// The app's unit and format settings, resolved for one quantity (NFR-08).
//
// The same conversion `QuantityDisplay` does, but as a function the caller can
// apply to many numbers - a colour bar formats five tick labels and a range,
// and mounting a component per label to do it would be five subscriptions to
// the same atom.
import { useMemo } from "react";
import { useAtomValue } from "jotai";
import { CATEGORY_DEFINITIONS, unitLabel, type QuantityCategory } from "./units";
import { formatConfigFamily, type FormatConfig } from "../store/formatAtoms";
import { digitsBeside, formatEntered, formatNumber, formatReserve, formatScientific } from "./numberFormat";
import { translate, useLocale, type Locale } from "../i18n";

export interface QuantityFormat {
  /** The unit's label, or null for a dimensionless quantity. */
  unit: string | null;
  /** A canonical value in the display unit, unrounded - for an export that
   *  wants the user's unit but not the display's rounding. */
  convert: (value: number) => number;
  /** A canonical value, converted and formatted for display. */
  text: (value: number) => string;
  /** The same for a number somebody entered: with more digits where the
   *  setting would show another one, 0.1 for a pressure of 0.05. */
  entered: (value: number) => string;
  /**
   * The same, but falling back to scientific notation outside the band where
   * a fixed-decimal setting still says anything.
   *
   * For a legend rather than for a field. A strain of 8.1e-5 under a two
   * decimal setting prints as "0,00", and a reserve factor at an unloaded edge
   * prints as seventeen digits of noise; both are the format setting being
   * applied outside the range it was chosen for.
   *
   * With a `limit`, in the canonical unit too, the text is on the same side of
   * it as the value.
   */
  compact: (value: number, limit?: number) => string;
}

/** Outside this band a fixed-decimal setting stops carrying information. */
const COMPACT_MAX = 1e5;
const COMPACT_MIN = 1e-3;

/**
 * The formatter itself, without React: what a CSV export or a report needs,
 * which run outside any component and read the settings with `store.get`.
 * The hook below is this plus the subscriptions, so there is one
 * implementation of what the user sees and not two that can drift apart.
 */
export function createQuantityFormatter(
  category: QuantityCategory,
  format: FormatConfig,
  locale: Locale,
): QuantityFormat {
  const definition = CATEGORY_DEFINITIONS[category];
  const unit = definition.units?.find((u) => u.id === format.unitId) ?? null;
  const convert = (value: number) => (unit ? unit.fromCanonical(value) : value);
  const loses = (shown: number) => {
    const read = Number(format.notation === "scientific" ? shown.toExponential(format.decimals) : shown.toFixed(format.decimals));
    return Math.abs(read - shown) > 1e-9 * Math.abs(shown);
  };
  const write = category === "reserveFactor" ? formatReserve : formatNumber;
  return {
    unit: unit ? unitLabel(unit, (key) => translate(locale, key)) : null,
    convert,
    text: (value: number) => write(convert(value), format, locale),
    entered: (value: number) => {
      const shown = convert(value);
      return Number.isFinite(shown) && loses(shown) ? formatEntered(shown, locale) : write(shown, format, locale);
    },
    compact: (value: number, limit?: number) => {
      const shown = convert(value);
      const magnitude = Math.abs(shown);
      if (limit !== undefined && Number.isFinite(shown)) {
        const scientific = format.notation === "scientific";
        const round = (digits: number) => (scientific ? shown.toExponential(digits) : shown.toFixed(digits));
        const decimals = digitsBeside(shown, convert(limit), format.decimals, round);
        if (decimals > format.decimals) return write(shown, { ...format, decimals }, locale);
      }
      return magnitude !== 0 && (magnitude >= COMPACT_MAX || magnitude < COMPACT_MIN)
        ? formatScientific(shown, 2, locale)
        : write(shown, format, locale);
    },
  };
}

export function useQuantityFormat(category: QuantityCategory): QuantityFormat {
  const locale = useLocale();
  const format = useAtomValue(formatConfigFamily(category));
  return useMemo(
    () => createQuantityFormatter(category, format, locale),
    [category, format, locale],
  );
}
