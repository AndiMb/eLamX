/** A typed or pasted number, or why it is none. */
export type NumberReading =
  | { ok: true; value: number }
  | { ok: false; reason: "empty" | "notANumber" }
  /** A separator that may group thousands. `readings` are the ways to write
   *  what may have been meant so that only one meaning is left. */
  | { ok: false; reason: "ambiguous"; readings: string[] };

export function decimalSeparator(locale: string): string {
  return numberFormatter(locale, {}).formatToParts(1.5).find((p) => p.type === "decimal")?.value ?? ".";
}

/**
 * Intl.NumberFormat handles locale-aware display, but has no matching parser.
 *
 * Both decimal separators are accepted in both languages - a ply of "0.125"
 * is typed that way on a German keyboard all the time - with one exception:
 * the separator of the OTHER language in front of exactly three digits may
 * just as well group thousands ("1.000" in German). Taken as a decimal it
 * would make a load a thousand times smaller, on the unsafe side, so it is
 * not guessed. After a leading zero there is nothing to group.
 */
export function readNumber(text: string, locale: string): NumberReading {
  // Phones and word processors write a typographic minus.
  const typed = text.trim().replace(/[\u2212\u2013]/g, "-");
  if (typed === "") return { ok: false, reason: "empty" };
  const own = decimalSeparator(locale);
  const grouped = /^([+-]?)([1-9]\d{0,2}(?:([.,])\d{3})(?:\3\d{3})*)(?:([.,])(\d*))?(e[+-]?\d+)?$/i.exec(typed);
  if (grouped) {
    const [, sign, whole, group, decimal, fraction = "", exponent = ""] = grouped;
    const single = whole.length <= 7 && decimal === undefined;
    if (decimal !== group && !(single && group === own)) {
      const plain = sign + whole.replaceAll(group, "") + (fraction ? own + fraction : "") + exponent;
      return { ok: false, reason: "ambiguous", readings: single ? [plain, typed.replace(group, own)] : [plain] };
    }
  }
  const normalized = typed.replace(",", ".");
  // `e+21` as well as `e21`: String() writes large numbers with the plus.
  if (!/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(normalized)) return { ok: false, reason: "notANumber" };
  const value = Number(normalized);
  return Number.isFinite(value) ? { ok: true, value } : { ok: false, reason: "notANumber" };
}

/** The number a text stands for, or null where it is not exactly one. */
export function parseLocaleNumber(text: string, locale: string): number | null {
  const read = readNumber(text, locale);
  return read.ok ? read.value : null;
}

/**
 * A number as it stands in an input field: every digit it has - nothing
 * rounded away that the user did not type - but with the decimal separator
 * of the app's language. `String(value)` alone put "0.000001" into a German
 * form whose every other field reads "0,0030". The exponent form String()
 * picks for very small or large values stays, and parseLocaleNumber reads
 * it back.
 */
export function formatEditable(value: number, locale: string): string {
  const text = String(value);
  const separator = decimalSeparator(locale);
  return separator === "." ? text : text.replace(".", separator);
}

// JSON has no representation for NaN/Infinity, and serde_json writes `null`
// for both. A degenerate laminate - most easily produced by deleting every
// layer, which leaves a singular all-zero ABD matrix - therefore sends back
// nulls sitting in fields the DTOs type as `number`, and `.toFixed()` on one
// of those takes down the whole panel. Every display path that formats a
// solver result has to survive it, so they run the value through here first.
export const NO_VALUE = "–";

export function isFiniteResult(value: number | null | undefined): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

export interface FormatConfig {
  decimals: number;
  notation: "fixed" | "scientific";
}

// No thousands separators, anywhere: "140.906" is a hundred and forty
// thousand to one reader and a hundred and forty to the next, because the
// separator of one language is the decimal mark of the other. Every number
// the app writes comes from here, so none can bring them back - which
// numberFormat.test.ts checks for the whole source.
const formatters = new Map<string, Intl.NumberFormat>();

/** The one place an `Intl.NumberFormat` for reading is made. */
export function numberFormatter(locale: string, options: Intl.NumberFormatOptions): Intl.NumberFormat {
  const key = `${locale}|${JSON.stringify(options)}`;
  let formatter = formatters.get(key);
  if (!formatter) {
    formatter = new Intl.NumberFormat(locale, { ...options, useGrouping: false, signDisplay: "negative" });
    formatters.set(key, formatter);
  }
  return formatter;
}

const fixedText = (value: number, digits: number, locale: string) =>
  numberFormatter(locale, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(value);

/** What is smaller than this in the unit it is shown in is the arithmetic's
 *  remainder of a zero, not a value whose digits got lost. */
const NOISE_FLOOR = 1e-10;

// The locale is passed in explicitly (rather than left to Intl's `undefined`
// = browser default) so the decimal separator follows the language the user
// picked IN THE APP: someone reading the English UI expects "1234.5" even on
// a German Windows.
//
// A value the chosen decimals would round to zero is written with a power of
// ten instead: "0,000" says there is nothing.
export function formatNumber(value: number, config: FormatConfig, locale: string, noiseFloor = NOISE_FLOOR): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  if (config.notation === "scientific") return formatScientific(value, config.decimals, locale);
  const magnitude = Math.abs(value);
  if (magnitude >= 1e15 || (magnitude >= noiseFloor && value !== 0 && Number(value.toFixed(config.decimals)) === 0)) {
    return formatScientific(value, Math.max(2, config.decimals), locale);
  }
  return fixedText(value, config.decimals, locale);
}

/**
 * How many decimals a reserve factor, its inverse or its margin needs so that
 * the text does not say something else than the number: 1 (or 0, the limit of
 * the margin) is only written for exactly that. RF 0.9996 with three decimals
 * would otherwise read "1.000" beside "fails".
 */
export function reserveDecimals(value: number, config: FormatConfig): number {
  const rounded = (digits: number) =>
    Number(config.notation === "scientific" ? value.toExponential(digits) : value.toFixed(digits));
  for (let digits = config.decimals; digits < 17; digits++) {
    const shown = rounded(digits);
    if ((shown === 1) === (value === 1) && (shown === 0) === (value === 0)) return digits;
    // Closer to zero than this is a case for a power of ten.
    if (shown === 0 && digits >= 6) return config.decimals;
  }
  return 17;
}

/** A reserve factor (or IRF, or margin) for reading. */
export function formatReserve(value: number, config: FormatConfig, locale: string): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return formatNumber(value, { ...config, decimals: reserveDecimals(value, config) }, locale, 0);
}

// The three helpers below replace `value.toFixed(n)`, `value.toExponential(n)`
// and `value.toPrecision(n)` at every display site. Those three always write
// a POINT as the decimal separator, which in a German UI put "3.019e+4" next
// to "0,40". Everything the user reads now goes through Intl with the locale
// the UI is running in.

/** Locale-aware `value.toFixed(digits)`. */
export function formatFixed(value: number | null | undefined, digits: number, locale: string): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return fixedText(value, digits, locale);
}

/** Locale-aware `value.toExponential(digits)`. */
export function formatScientific(
  value: number | null | undefined,
  digits: number,
  locale: string,
): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return numberFormatter(locale, {
    notation: "scientific",
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  }).format(value);
}

/** Locale-aware `value.toPrecision(digits)`. */
export function formatSignificant(
  value: number | null | undefined,
  digits: number,
  locale: string,
): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return numberFormatter(locale, { maximumSignificantDigits: digits }).format(value);
}

/**
 * `digits`, or as many more as it takes for the text to be on the same side of
 * the limit as the value: a load factor of 0.99996 is not "1", and a
 * deflection of 5.0004 not "5" beside a limit of 5.
 */
export function digitsBeside(value: number, limit: number, digits: number, round: (digits: number) => string): number {
  const side = Math.sign(value - limit);
  let enough = digits;
  while (enough < 17 && Math.sign(Number(round(enough)) - limit) !== side) enough++;
  return enough;
}

/** `formatSignificant` for a value that is read against `limit`. */
export function formatSignificantBeside(value: number | null | undefined, limit: number, digits: number, locale: string): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return formatSignificant(value, digitsBeside(value, limit, digits, (d) => value.toPrecision(d)), locale);
}

/** `formatFixed` for a value that is read against `limit`. */
export function formatFixedBeside(value: number | null | undefined, limit: number, digits: number, locale: string): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return formatFixed(value, digitsBeside(value, limit, digits, (d) => value.toFixed(d)), locale);
}

/** Digits nobody types more of: a number shown with them reads as the one
 *  that was entered. The raw data has them all. */
export const ENTERED_DIGITS = 7;

export function formatEntered(value: number | null | undefined, locale: string): string {
  const plain = formatSignificant(value, ENTERED_DIGITS, locale);
  if (!isFiniteResult(value) || value === 0 || Math.abs(value) >= 1e-3 || plain.length <= 9) return plain;
  // A strain of 0.0005 is short enough; one of seven digits is all zeros.
  const [mantissa] = Number(value.toPrecision(ENTERED_DIGITS)).toExponential().split("e");
  return formatScientific(value, mantissa.split(".")[1]?.length ?? 0, locale);
}

/**
 * Below this fraction of a matrix's largest entry, a value is the arithmetic's
 * own noise rather than a result: a balanced laminate's B matrix comes back as
 * ~1e-13 where it is exactly zero, and printed as `1,000E-13` that reads like
 * a coupling term nobody put there. eLamX 3.x never had the problem because
 * its stiffness format is a plain `0.0`, which collapses the same value to
 * `0,0`; this is that effect made explicit rather than a side effect of the
 * number of decimals.
 *
 * Double precision leaves about 1e-16 per operation, a thick laminate about
 * 1e-14 in total; a real coupling of a millionth of a degree is still 1e-8.
 */
export const NEGLIGIBLE_FRACTION = 1e-12;

/** The largest absolute entry of a matrix, ignoring non-finite ones. */
export function matrixScale(matrix: number[][]): number {
  let scale = 0;
  for (const row of matrix) {
    for (const value of row) {
      if (isFiniteResult(value)) scale = Math.max(scale, Math.abs(value));
    }
  }
  return scale;
}

/** A raw value: six significant digits, and a power of ten where the zeros of
 *  the plain form would have to be counted. Nothing is rounded to zero, nor
 *  to 1 - beyond the arithmetic's noise, a reserve factor may be just below. */
export function formatRaw(value: number, locale: string): string {
  const magnitude = Math.abs(value);
  if (Math.abs(value - 1) > 1e-12 && Math.abs(value - 1) < 1e-3) return formatSignificantBeside(value, 1, 6, locale);
  return magnitude !== 0 && (magnitude < 1e-3 || magnitude >= 1e9)
    ? formatScientific(value, 5, locale)
    : formatSignificant(value, 6, locale);
}

/** A value among others of its kind, for a table column that is read down:
 *  the arithmetic's noise beside the largest of them is a zero. */
export function withoutNoise(value: number, scale: number): number {
  return isFiniteResult(value) && Math.abs(value) < NEGLIGIBLE_FRACTION * scale ? 0 : value;
}

/** A position over the thickness, in mm: one that is off by less than any
 *  machine could make it lies in the middle. */
export const withoutLengthNoise = (z: number) => withoutNoise(z, 1);

/**
 * What an entry of an ABD matrix (or its inverse) is small against: its own
 * block. A, B and D have different units, so against the largest entry of all
 * six by six the D matrix of a thin laminate would count as noise. B lies
 * between the two, as the geometric mean.
 */
export function blockScale(matrix: number[][], i: number, j: number): number {
  const block = (from: number) => matrixScale(matrix.slice(from, from + 3).map((row) => row.slice(from, from + 3)));
  if (i < 3 && j < 3) return block(0);
  if (i >= 3 && j >= 3) return block(3);
  return Math.sqrt(block(0) * block(3));
}

/** A matrix entry, with everything below the noise threshold shown as zero. */
export function formatMatrixEntry(
  value: number | null | undefined,
  scale: number,
  digits: number,
  locale: string,
): string {
  if (!isFiniteResult(value)) return NO_VALUE;
  return withoutNoise(value, scale) === 0 ? fixedText(0, 1, locale) : formatScientific(value, digits, locale);
}
