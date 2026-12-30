// The core's raw data (`compute_raw`) as tables and files - one way for every
// calculation, so that a new one needs no display of its own.
//
// Numbers stay in the units the core computes in, whatever units the user
// reads the pages in: raw data is for recalculating, and a file of it has to
// mean the same on every machine.
import { toDelimited, type Cell, type SerializeOptions, type TableModel } from "./export/table";
import type { Locale } from "../i18n";
import type { Quantity } from "./generated/Quantity";
import type { RawData } from "./generated/RawData";
import type { RawNumber } from "./generated/RawNumber";
import { labelIn, symbolIn } from "./rawSymbols";
import type { Translate } from "./tables";

export interface RawTablesContext {
  t: Translate;
  locale: Locale;
  /** What an id in the request is called on screen. */
  names: Record<string, string>;
}

function cellOf(value: RawNumber): Cell {
  if (value === "Infinity") return "∞";
  return value === "-Infinity" ? "−∞" : value;
}

const withUnit = (text: string, unit: string) => (unit ? `${text} [${unit}]` : text);

function heading({ name, symbol, unit }: Quantity, locale: Locale): string {
  return withUnit([name[locale], symbolIn(symbol, locale)].filter(Boolean).join(" "), unit);
}

/** What a list runs over; two of the same can stand side by side. */
const listKey = ({ axes: [axis] }: Quantity) => JSON.stringify([axis.name, axis.labels]);

/**
 * The quantities as tables, in the core's order: single numbers in one list,
 * lists over the same thing side by side, everything else a table of its own
 * with the last axis across.
 */
export function quantityTables(quantities: readonly Quantity[], { t, locale }: RawTablesContext): TableModel[] {
  // The core's R∥t is R∥,z on the German pages.
  const name = (label: string) =>
    labelIn(label, locale).replace(/^(R[∥⊥])([tc])$/, (_, base, sense) => `${base},${t(sense === "t" ? "material.sym.tension" : "material.sym.compression")}`);
  const tables: TableModel[] = [];
  const single = quantities.filter((q) => q.axes.length === 0);
  if (single.length > 0) {
    tables.push({
      title: t("rawData.single"),
      columns: [
        { key: "name", label: t("raw.quantity") },
        { key: "symbol", label: t("rawData.symbol") },
        { key: "value", label: t("raw.value") },
        { key: "unit", label: t("raw.unit") },
      ],
      rows: single.map((q) => [q.name[locale], symbolIn(q.symbol, locale), cellOf(q.values[0]), q.unit]),
    });
  }
  const lists = new Map<string, Quantity[]>();
  for (const q of quantities) {
    if (q.axes.length === 1) lists.set(listKey(q), [...(lists.get(listKey(q)) ?? []), q]);
  }
  for (const q of quantities) {
    if (q.axes.length === 0) continue;
    if (q.axes.length === 1) {
      const together = lists.get(listKey(q));
      if (!together) continue;
      lists.delete(listKey(q));
      const [axis] = q.axes;
      const alone = together.length === 1;
      tables.push({
        title: alone ? heading(q, locale) : t("rawData.per", { axis: axis.name[locale] }),
        columns: [
          { key: "label", label: axis.name[locale] },
          ...together.map((entry) => ({
            key: entry.id,
            label: alone ? withUnit(symbolIn(entry.symbol, locale) || t("raw.value"), entry.unit) : heading(entry, locale),
          })),
        ],
        rows: axis.labels.map((label, i) => [name(label), ...together.map((entry) => cellOf(entry.values[i]))]),
      });
      continue;
    }
    const down = q.axes.slice(0, -1);
    const across = q.axes[q.axes.length - 1].labels;
    const count = down.reduce((product, axis) => product * axis.labels.length, 1);
    tables.push({
      title: heading(q, locale),
      columns: [
        ...down.map((axis, i) => ({ key: `axis${i}`, label: axis.name[locale] })),
        ...across.map((label, i) => ({ key: `c${i}`, label: name(label) })),
      ],
      rows: Array.from({ length: count }, (_, row) => {
        const labels: string[] = [];
        let rest = row;
        for (const axis of [...down].reverse()) {
          labels.unshift(name(axis.labels[rest % axis.labels.length]));
          rest = Math.floor(rest / axis.labels.length);
        }
        const start = row * across.length;
        return [...labels, ...q.values.slice(start, start + across.length).map(cellOf)];
      }),
    });
  }
  return tables;
}

type Json = Record<string, unknown>;
const isObject = (value: unknown): value is Json => value !== null && typeof value === "object" && !Array.isArray(value);

/** The leaves of a value by their path, `loads.n_x`. */
function leaves(value: unknown, path = ""): [string, Cell][] {
  if (Array.isArray(value)) return value.flatMap((child, i) => leaves(child, `${path}[${i + 1}]`));
  if (isObject(value)) return Object.entries(value).flatMap(([key, child]) => leaves(child, path ? `${path}.${key}` : key));
  return [[path, typeof value === "number" || typeof value === "string" || value === null ? value : String(value)]];
}

/**
 * A request or an answer as tables, under the names the core gives its parts:
 * everything single in one list, every list of things - plies, materials,
 * modes - in a table of its own, turned so that the longer side runs down.
 */
export function jsonTables(value: unknown, title: string, { t, names }: RawTablesContext): TableModel[] {
  const named = (cell: Cell): Cell => (typeof cell === "string" ? (names[cell] ?? cell) : cell);
  const plain: [string, Cell][] = [];
  const lists: TableModel[] = [];

  const list = (path: string, items: [string, unknown][]) => {
    const flat = items.map(([, item]) => new Map(leaves(item)));
    const keys = [...new Set(flat.flatMap((item) => [...item.keys()]))];
    const labels = items.map(([label]) => String(named(label)));
    const across = keys.length <= items.length || keys.length <= 8;
    lists.push({
      title: path,
      columns: [
        { key: "label", label: across ? "" : t("raw.quantity") },
        ...(across ? keys : labels).map((label, i) => ({ key: `c${i}`, label: label || t("raw.value") })),
      ],
      rows: across
        ? flat.map((item, i) => [labels[i], ...keys.map((key) => named(item.get(key) ?? null))])
        : keys.map((key) => [key, ...flat.map((item) => named(item.get(key) ?? null))]),
    });
  };

  const visit = (node: unknown, path: string) => {
    if (Array.isArray(node) && node.length > 0) {
      if (node.some((child) => child !== null && typeof child === "object") || node.length > 12) {
        list(path || title, node.map((child, i) => [String(i + 1), child]));
        return;
      }
    } else if (isObject(node)) {
      const entries = Object.entries(node);
      // A map from ids is a list as well; an object with one part is not.
      if (path && entries.length > 0 && entries.every(([key, child]) => isObject(child) && key in names)) {
        list(path, entries);
        return;
      }
      for (const [key, child] of entries) visit(child, path ? `${path}.${key}` : key);
      return;
    }
    for (const [key, cell] of leaves(node, path)) plain.push([key, named(cell)]);
  };
  visit(value, "");

  const first: TableModel = {
    title,
    columns: [
      { key: "path", label: t("raw.quantity") },
      { key: "value", label: t("raw.value") },
    ],
    rows: plain,
  };
  return plain.length > 0 ? [first, ...lists] : lists;
}

/** Every table in one CSV: each under its title, a blank line between. */
export function tablesCsv(tables: readonly TableModel[], options: SerializeOptions): string {
  return tables
    .map((table) => toDelimited({ title: "", columns: [{ key: "title", label: table.title }], rows: [] }, options) + toDelimited(table, options))
    .join("\r\n");
}

/** The core's answer as it is, headed by what it belongs to and what asked
 *  for it. Lists of numbers stay on one line: a system matrix would otherwise
 *  be a file of a million lines. */
export function rawFile(raw: RawData, about: { calculation: string; version: string; build: string }): string {
  return JSON.stringify(
    { program: "eLamX Web", ...about, units: "mm, N, MPa, t/mm³, K, deg", ...raw },
    null,
    2,
  ).replace(/\[\s+([-+.\deE,\s]+?)\s+\]/g, (_, numbers: string) => `[${numbers.replace(/\s+/g, " ")}]`);
}
