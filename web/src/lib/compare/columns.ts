// Which columns the comparison has.
//
// What is chosen are laminates under their load cases; what is shown may be
// fewer. Under one common load a laminate is one column, however many of its
// load cases were chosen, and a load case that was deleted since is the
// laminate's first one. The page and the report both go by this list, so the
// key of a column says what it was computed from and is there only once.
import type { Variant } from "../../store/comparisonAtoms";
import { columnKey } from "../../store/derivedAtoms";
import { loadCasesOf, type LaminateConfig } from "../../store/laminateAtoms";

export interface ColumnSource {
  /** Undefined for a laminate the project does not have. */
  laminate: (id: string) => LaminateConfig | undefined;
  hasSnapshot: (id: string) => boolean;
  /** The id of the load every column is calculated with, if there is one. */
  common: string | null;
}

export interface ChosenColumn {
  key: string;
  /** With a load case the laminate has. */
  variant: Variant;
}

/** The column a chosen variant is in, or null where there is nothing to show. */
export function columnOf(variant: Variant, { laminate, hasSnapshot, common }: ColumnSource): ChosenColumn | null {
  const at = (v: Variant): ChosenColumn => ({ key: columnKey(common === null ? v : { ...v, loadCaseId: common }), variant: v });
  if (variant.snapshotId) return hasSnapshot(variant.snapshotId) ? at(variant) : null;
  const config = laminate(variant.laminateId);
  if (!config) return null;
  const cases = loadCasesOf(config);
  const { id } = cases.find((c) => c.id === variant.loadCaseId) ?? cases[0];
  return at({ laminateId: variant.laminateId, loadCaseId: id });
}

/** The columns in the order they were chosen in, each once. */
export function columnsOf(variants: readonly Variant[], source: ColumnSource): ChosenColumn[] {
  const columns = new Map<string, ChosenColumn>();
  for (const variant of variants) {
    const column = columnOf(variant, source);
    if (column && !columns.has(column.key)) columns.set(column.key, column);
  }
  return [...columns.values()];
}
