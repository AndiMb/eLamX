// The raw data of the modules' core as the tables every page shows. The core
// describes each quantity itself - name, unit, what its axes are - so this knows
// none of them by name.
import type { Quantity } from "../generated/Quantity";
import type { RawData as CoreRawData } from "../generated/RawData";
import type { RawText } from "../generated/RawText";
import type { Cell, TableModel } from "../export/table";
import { genericRawData, type RawData } from "../rawData";
import type { Translate } from "../tables";
import type { Locale } from "../../i18n";

/** More labels than this along the last axis stand below each other. */
const MAX_COLUMNS = 24;

function heading({ name, symbol, unit }: Quantity, locale: Locale): string {
  return `${name[locale]}${symbol ? `, ${symbol}` : ""}${unit ? ` [${unit}]` : ""}`;
}

/** One quantity as a table: its last axis across, the others down. */
export function quantityTable(quantity: Quantity, valueLabel: string, locale: Locale): TableModel {
  const { axes, values } = quantity;
  const last = axes.at(-1);
  const across = axes.length > 1 && last && last.labels.length <= MAX_COLUMNS ? last : null;
  const down = across ? axes.slice(0, -1) : axes;
  const width = across ? across.labels.length : 1;
  const rows: Cell[][] = [];
  for (let at = 0; at < values.length; at += width) {
    const labels: Cell[] = [];
    let rest = at / width;
    for (const axis of [...down].reverse()) {
      labels.unshift(axis.labels[rest % axis.labels.length]);
      rest = Math.floor(rest / axis.labels.length);
    }
    rows.push([...labels, ...values.slice(at, at + width)]);
  }
  return {
    title: heading(quantity, locale),
    columns: [
      ...down.map((axis, i) => ({ key: `axis${i}`, label: axis.name[locale] })),
      ...(across ? across.labels : [valueLabel]).map((label, i) => ({ key: `value${i}`, label })),
    ],
    rows,
  };
}

/** Everything the core worked out. */
export function moduleRawData(core: CoreRawData, t: Translate, locale: Locale): RawData {
  const raw = genericRawData(core.input, core.result, t);
  const single = core.quantities.filter((q) => q.axes.length === 0);
  const tables: TableModel[] = [notesTable(core.notes, t, locale)];
  if (single.length > 0) {
    tables.push({
      title: t("rawData.single"),
      columns: [
        { key: "quantity", label: t("raw.quantity") },
        { key: "value", label: t("raw.value") },
      ],
      rows: single.map((q) => [heading(q, locale), q.values[0]]),
    });
  }
  tables.push(...core.quantities.filter((q) => q.axes.length > 0).map((q) => quantityTable(q, t("raw.value"), locale)));
  const [input, result] = raw.sections;
  return { ...raw, sections: [input, { id: "intermediate", tables }, result] };
}

function notesTable(notes: readonly RawText[], t: Translate, locale: Locale): TableModel {
  return { title: t("rawData.notes"), columns: [{ key: "note", label: t("rawData.notes") }], rows: notes.map((n) => [n[locale]]) };
}
