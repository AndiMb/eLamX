// A result table as data, for everything that takes a table out of the app:
// the clipboard (TSV and HTML for Excel), a CSV file, later the PDF report.
//
// The screen formats numbers for reading - rounded to the chosen decimals,
// in the language of the interface - and none of that belongs in a file someone
// will compute with. So a table here holds the CANONICAL numbers, the same
// ones the core returned, and each serializer decides how to write them:
// converted into the unit the user picked (a column says which quantity it
// is), at full precision unless asked for the display's rounding.

import { createQuantityFormatter } from "../quantityFormat";
import { digitsBeside, formatEntered, formatFixed, formatFixedBeside, formatSignificant, formatSignificantBeside, NO_VALUE, reserveDecimals } from "../numberFormat";
import type { QuantityCategory } from "../units";
import type { FormatConfig } from "../../store/formatAtoms";
import type { Locale } from "../../i18n";

export interface TableModel {
  title: string;
  columns: Column[];
  rows: Cell[][];
}

export interface Column {
  key: string;
  label: string;
  /** The quantity a numeric column holds. Its unit goes into the header, and
   *  its numbers are converted into that unit; without one they are written
   *  as they are. */
  category?: QuantityCategory;
  /** Decimals a column without a category is shown with - a ply number has
   *  none, an angle one. Without it the screen shows four significant
   *  digits. Only the display uses it; a file gets every digit. */
  decimals?: number;
  /** What the numbers of a column without a category are read against, 1 for
   *  a load factor: none is rounded onto it or past it. */
  limit?: number;
  /** Numbers somebody entered: shown with more digits than the setting has
   *  where it would show another number. Only for the display. */
  entered?: true;
  /** The label and the texts of the column are the program's own, with an
   *  index written as in `K_t`; the report sets them. */
  notation?: true;
}

/** A number in the core's canonical unit, a text, or nothing. */
export type Cell = number | string | null;

export interface SerializeOptions {
  /** Language of the unit labels. */
  locale: Locale;
  /** Field separator; ignored by `toHtmlTable`. */
  sep: string;
  /** Decimal separator. */
  decimal: string;
  /** `full`: every digit the number has, so a value read back is the value
   *  written. `display`: rounded as the screen rounds it. */
  precision: "full" | "display";
  /** The user's unit and format setting for a quantity - in the app
   *  `(c) => store.get(formatConfigFamily(c))`. Without it every column is
   *  written in the core's canonical unit, with no unit in the header. */
  formats?: (category: QuantityCategory) => FormatConfig;
}

/** What a spreadsheet in that language expects when it opens a CSV: German
 *  Excel splits on `;`, because `,` is its decimal separator. */
export function delimitedDefaults(locale: Locale): Pick<SerializeOptions, "sep" | "decimal"> {
  return locale === "de" ? { sep: ";", decimal: "," } : { sep: ",", decimal: "." };
}

interface PreparedColumn {
  header: string;
  number: (value: number) => string;
}

function prepare(table: TableModel, options: SerializeOptions): PreparedColumn[] {
  return table.columns.map((column) => {
    const config = column.category && options.formats?.(column.category);
    const formatter =
      column.category && config
        ? createQuantityFormatter(column.category, config, options.locale)
        : null;
    const convert = formatter ? formatter.convert : (v: number) => v;
    const round = (v: number): string => {
      if (options.precision === "display" && !config && column.decimals !== undefined) {
        const { decimals, limit } = column;
        return v.toFixed(limit === undefined ? decimals : digitsBeside(v, limit, decimals, (d) => v.toFixed(d)));
      }
      if (options.precision === "full" || !config) {
        // The shortest text that reads back as the same double - 17
        // significant digits where it needs them, and not "0.1000000000000000055".
        return String(v);
      }
      const decimals = column.category === "reserveFactor" ? reserveDecimals(v, config) : config.decimals;
      return config.notation === "scientific" || (Math.abs(v) >= 1e-10 && Number(v.toFixed(decimals)) === 0)
        ? v.toExponential(decimals)
        : v.toFixed(decimals);
    };
    return {
      header: formatter?.unit ? `${column.label} [${formatter.unit}]` : column.label,
      number: (value: number) => {
        // No value is an empty field rather than "NaN" or "–": a spreadsheet
        // treats an empty cell as missing and a text as a text.
        if (!Number.isFinite(value)) return "";
        return round(convert(value)).replace(".", options.decimal);
      },
    };
  });
}

function cellText(cell: Cell, column: PreparedColumn): string {
  if (cell === null) return "";
  return typeof cell === "number" ? column.number(cell) : defuse(cell);
}

/**
 * Keeps a text cell from being read as a formula.
 *
 * Text cells carry names out of the project - of plies, materials, load
 * cases - and a project is a file someone may have sent. A spreadsheet
 * evaluates a field that starts with `=`, `+`, `-` or `@` (and some with a
 * tab or a carriage return), so a material named `=HYPERLINK(...)` would
 * arrive as a live formula. The usual defence is a leading apostrophe, which
 * makes the field text. Number cells are formatted by us and never get one,
 * and neither does a text that is only a signed number, such as "-45".
 */
export function defuse(text: string): string {
  if (!/^[=+\-@\t\r]/.test(text)) return text;
  if (/^[+-]?[\d.,\s]+$/.test(text)) return text;
  return `'${text}`;
}

/** Quotes a field that would otherwise be split or run into the next one. */
function quote(field: string, sep: string): string {
  return field.includes(sep) || /["\r\n]/.test(field) || field !== field.trim()
    ? `"${field.replaceAll('"', '""')}"`
    : field;
}

/**
 * The table as CSV or TSV: a header row with units, then one row per row.
 * Lines end in CRLF, which is what RFC 4180 and Excel expect. The title is
 * not part of it - a line above the header would be read as the header.
 */
export function toDelimited(table: TableModel, options: SerializeOptions): string {
  const columns = prepare(table, options);
  const lines = [
    columns.map((c) => quote(c.header, options.sep)),
    ...table.rows.map((row) =>
      columns.map((column, i) => quote(cellText(row[i] ?? null, column), options.sep)),
    ),
  ];
  return lines.map((fields) => fields.join(options.sep)).join("\r\n") + "\r\n";
}

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

/**
 * The table as HTML, for the clipboard: Excel and word processors paste it
 * as a real table, with the title as its caption. Numbers are written as in
 * `toDelimited`, so they arrive as numbers in the spreadsheet's language.
 */
export function toHtmlTable(table: TableModel, options: Omit<SerializeOptions, "sep">): string {
  const columns = prepare(table, { ...options, sep: "\t" });
  const head = columns.map((c) => `<th>${escapeHtml(c.header)}</th>`).join("");
  const body = table.rows
    .map(
      (row) =>
        `<tr>${columns
          .map((column, i) => {
            const cell = row[i] ?? null;
            const text = escapeHtml(cellText(cell, column));
            return typeof cell === "number" ? `<td align="right">${text}</td>` : `<td>${text}</td>`;
          })
          .join("")}</tr>`,
    )
    .join("");
  return (
    `<table><caption>${escapeHtml(table.title)}</caption>` +
    `<thead><tr>${head}</tr></thead><tbody>${body}</tbody></table>`
  );
}

/** A table as the screen would show it: every cell a finished text. */
export interface DisplayTable {
  headers: string[];
  rows: string[][];
  /** Per column, whether it holds numbers - they are right-aligned. */
  numeric: boolean[];
}

/**
 * The table formatted for reading rather than for computing with - the
 * report's version of it. Numbers are converted into the user's unit and
 * rounded as the screen does, in the report's language; a
 * missing value is the dash the screen shows.
 */
export function toDisplayTable(
  table: TableModel,
  options: Pick<SerializeOptions, "locale" | "formats">,
): DisplayTable {
  const formatters = table.columns.map((column) => {
    const config = column.category && options.formats?.(column.category);
    if (column.category && config) {
      const formatter = createQuantityFormatter(column.category, config, options.locale);
      return {
        header: formatter.unit ? `${column.label} [${formatter.unit}]` : column.label,
        number: column.entered ? formatter.entered : formatter.text,
      };
    }
    const { limit } = column;
    if (limit !== undefined) {
      return {
        header: column.label,
        number: (v: number) =>
          column.decimals !== undefined
            ? formatFixedBeside(v, limit, column.decimals, options.locale)
            : formatSignificantBeside(v, limit, 4, options.locale),
      };
    }
    return {
      header: column.label,
      number: (v: number) =>
        column.decimals !== undefined
          ? formatFixed(v, column.decimals, options.locale)
          : column.entered
            ? formatEntered(v, options.locale)
            : formatSignificant(v, 4, options.locale),
    };
  });
  return {
    headers: formatters.map((f) => f.header),
    rows: table.rows.map((row) =>
      formatters.map((f, i) => {
        const cell = row[i] ?? null;
        if (cell === null) return NO_VALUE;
        return typeof cell === "number" ? f.number(cell) : cell;
      }),
    ),
    numeric: table.columns.map((_, i) => table.rows.some((row) => typeof row[i] === "number")),
  };
}
