// The rows of the comparison as data: what a column has in each, and which of
// them tell the columns apart.
import type { CompareColumn } from "../../store/comparisonColumns";
import type { ModuleFigureId } from "../../store/moduleFigureAtoms";
import { compareValues, comparable, directionOf, type Verdict } from "./direction";

export type CompareGroup = "result" | "modules" | "layup" | "stiffness" | "load";

export interface CompareRow {
  key: string;
  group: CompareGroup;
  /** The cell as a string that is equal exactly when two columns agree. */
  same: (column: CompareColumn) => string;
  /** The cell as a number, where the row has one. */
  value?: (column: CompareColumn) => number | null;
}

/** Nine digits: rounding noise is not a difference. */
const text = (v: number | null | undefined) => (v === null || v === undefined || !Number.isFinite(v) ? "-" : v.toPrecision(9));

const numeric = (key: string, group: CompareGroup, value: (c: CompareColumn) => number | null | undefined): CompareRow => ({
  key,
  group,
  value: (c) => value(c) ?? null,
  same: (c) => text(value(c)),
});

export const FIGURES: ModuleFigureId[] = ["bucklingFactor", "maxDeflection", "fundamentalFrequency", "lpfFirstMatrix", "lpfFinal"];
export const STIFFNESSES = ["ex_simple", "ey_simple", "g_simple", "nuxy_simple"] as const;

/** The reserve factor where one may be given: with a strength missing there
 *  is none, rather than the zero of the gap. */
export function reserveOf(c: CompareColumn): number | null {
  return c.verdict?.state === "holds" || c.verdict?.state === "fails" ? c.verdict.rf.minimal_reserve_factor : null;
}

/** Results first, then what may explain them. */
export function compareRows(columns: readonly CompareColumn[]): CompareRow[] {
  const shown = FIGURES.filter((id) => columns.some((c) => id in c.figures));
  return [
    {
      key: "verdict",
      group: "result",
      same: (c) => (c.verdict?.state ?? "-") + (c.verdict?.state === "missingStrengths" ? c.missing.join() : ""),
      value: (c) => (c.verdict?.state === "holds" ? 1 : c.verdict?.state === "fails" ? 0 : null),
    },
    numeric("minRf", "result", reserveOf),
    numeric("failedPlies", "result", (c) =>
      c.missing.length === 0 ? c.result?.layer_results.filter((l) => l.failed).length : null,
    ),
    ...shown.map((id) => numeric(id, "modules", (c) => c.figures[id])),
    { key: "stack", group: "layup", same: (c) => c.notation },
    numeric("plies", "layup", (c) => c.plies),
    numeric("thickness", "layup", (c) => c.thickness),
    numeric("areaWeight", "layup", (c) => c.areaWeight),
    ...STIFFNESSES.map((id) => numeric(id, "stiffness", (c) => c.result?.engineering_constants[id])),
    ...[0, 1, 2, 3, 4, 5].map(
      (i): CompareRow => ({
        key: `dof-${i}`,
        group: "load",
        same: (c) => `${c.useStrain[i] ? "e" : "n"}:${c.dofValues[i]}`,
      }),
    ),
    { key: "hygrothermal", group: "load", same: (c) => `${c.deltaT}/${c.deltaH}/${Boolean(c.keepHygrothermalConstant)}` },
  ];
}

export interface SplitRows {
  different: CompareRow[];
  same: CompareRow[];
}

/** The rows that tell the columns apart, and the others. A single column has
 *  nothing to be told apart from, so all of its rows are shown. */
export function splitRows(rows: readonly CompareRow[], columns: readonly CompareColumn[]): SplitRows {
  if (columns.length < 2) return { different: [...rows], same: [] };
  const differs = (row: CompareRow) => new Set(columns.map(row.same)).size > 1;
  return { different: rows.filter(differs), same: rows.filter((r) => !differs(r)) };
}

export interface Difference {
  differs: boolean;
  verdict: Verdict;
  /** In percent of the first column; null where that says nothing. */
  percent: number | null;
}

const NO_PERCENT = ["verdict", "failedPlies"];

export function differenceTo(row: CompareRow, column: CompareColumn, reference: CompareColumn): Difference {
  if (column === reference || row.same(column) === row.same(reference)) {
    return { differs: false, verdict: "neutral", percent: null };
  }
  const value = comparable(row.key, row.value?.(column) ?? null);
  const base = comparable(row.key, row.value?.(reference) ?? null);
  const percent =
    value !== null && base !== null && base !== 0 && Number.isFinite(value / base) && !NO_PERCENT.includes(row.key)
      ? (value / base - 1) * 100 * Math.sign(base)
      : null;
  return { differs: true, verdict: compareValues(directionOf(row.key), value, base), percent };
}
