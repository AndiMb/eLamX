// A ply's failure criteria as one ordered list (F2.1).
//
// The row keeps them apart - `criterionId` is the primary criterion, the one
// every eLamX stores and reads, and `extraCriteria` the rest, their load levels
// beside them - because that is how the file keeps them. Everything that edits
// them works on the list, and these functions are the only place the two views
// meet.

import type { LayerRow } from "./constants";
import type { CriterionId } from "./types";

/** A criterion and the share of the load at which it has to hold. */
export interface CriterionCheck {
  id: CriterionId;
  level: number;
}

/** The largest load level the core takes. */
export const MAX_LEVEL = 10;
export const isLevel = (level: number) => level > 0 && level <= MAX_LEVEL;

type CriteriaRow = Pick<LayerRow, "criterionId" | "extraCriteria" | "criterionLevel" | "extraLevels">;

/** The ply's checks, primary first. The same criterion counts twice only at
 *  different levels, as a file may have it. */
export function checksOf(row: CriteriaRow): CriterionCheck[] {
  return dedupe([
    { id: row.criterionId, level: row.criterionLevel ?? 1 },
    ...(row.extraCriteria ?? []).map((id, i) => ({ id, level: row.extraLevels?.[i] ?? 1 })),
  ]);
}

/** The ply's criteria, primary first, each once. */
export function criteriaOf(row: CriteriaRow): CriterionId[] {
  return [...new Set(checksOf(row).map((c) => c.id))];
}

/** `row` with its checks replaced by `list` (primary first). An empty list
 *  leaves the row as it is: a ply always has a criterion. What says nothing -
 *  no further criteria, full load - is absent, so a row with one criterion
 *  looks exactly as it did before there could be more. */
/** Whether a ply has a criterion that need not hold at the full load, but at
 *  another level: some calculations go by the actual load alone. */
export function hasLoadLevel(layers: readonly Pick<LayerRow, "criterionLevel" | "extraLevels">[]): boolean {
  return layers.some((l) => [l.criterionLevel, ...(l.extraLevels ?? [])].some((level) => level !== undefined && level !== 1));
}

export function withChecks<T extends CriteriaRow>(row: T, list: readonly CriterionCheck[]): T {
  const unique = dedupe(list);
  if (unique.length === 0) return row;
  const { extraCriteria: _extra, criterionLevel: _level, extraLevels: _levels, ...rest } = row;
  const [primary, ...extra] = unique;
  return {
    ...rest,
    criterionId: primary.id,
    ...(primary.level !== 1 ? { criterionLevel: primary.level } : {}),
    ...(extra.length > 0 ? { extraCriteria: extra.map((c) => c.id) } : {}),
    ...(extra.some((c) => c.level !== 1) ? { extraLevels: extra.map((c) => c.level) } : {}),
  } as T;
}

/** A new primary criterion from the table's dropdown: it takes the first
 *  place, and leaves the extras if it was one of them - with its load level.
 *  Any other starts at full load: the level was the old one's. */
export function withPrimary<T extends CriteriaRow>(row: T, primary: CriterionId): T {
  const checks = checksOf(row);
  const own = checks.find((c) => c.id === primary) ?? { id: primary, level: 1 };
  return withChecks(row, [own, ...checks.slice(1).filter((c) => c.id !== primary)]);
}

/** The load levels as the core takes them; nothing where all are 1. */
export function levelsDto(row: CriteriaRow): { criterion_level?: number; extra_levels?: number[] } {
  return {
    ...(row.criterionLevel !== undefined ? { criterion_level: row.criterionLevel } : {}),
    ...(row.extraLevels ? { extra_levels: row.extraLevels } : {}),
  };
}

/** Moves the entry at `index` one place up (-1) or down (+1); out of range
 *  leaves the list as it is. */
export function moveCriterion<T>(list: readonly T[], index: number, direction: -1 | 1): T[] {
  const target = index + direction;
  if (index < 0 || index >= list.length || target < 0 || target >= list.length) return [...list];
  const next = [...list];
  [next[index], next[target]] = [next[target], next[index]];
  return next;
}

/** Appends a criterion that is not in the list yet, at full load. */
export function addCriterion(list: readonly CriterionCheck[], id: CriterionId): CriterionCheck[] {
  return list.some((c) => c.id === id) ? [...list] : [...list, { id, level: 1 }];
}

/** Removes a criterion - unless it is the only one. */
export function removeCriterion<T>(list: readonly T[], index: number): T[] {
  if (list.length <= 1) return [...list];
  return list.filter((_, i) => i !== index);
}

function dedupe(list: readonly CriterionCheck[]): CriterionCheck[] {
  return list.filter((check, i) => list.findIndex((c) => c.id === check.id && c.level === check.level) === i);
}
