import { RotateCcw, Trash2 } from "lucide-react";
import type { DrapingFigures } from "../../lib/generated/DrapingFigures";
import { recordsTableModel } from "../../lib/export/records";
import { formatFixed } from "../../lib/numberFormat";
import { useLocale, useT } from "../../i18n";
import { Info } from "../Info";
import { Panel } from "../Panel";
import { ResponsiveTable, type ResponsiveTableColumn } from "../ResponsiveTable";
import { TableActions } from "../TableActions";

export interface FiguresRow {
  id: string;
  name: string;
  /** undefined while it is being worked out, null where the draping is not possible. */
  figures: DrapingFigures | null | undefined;
  /** Its place among the kept rows; without one it is a variant being shown. */
  kept?: number;
}

const FIGURES = [
  ["maximumShear", (f) => f.maximum_shear, 1],
  ["meanShear", (f) => f.mean_shear, 1],
  ["shareAbove", (f, limit) => 100 * f.shares_above[limit], 1],
  ["maximumDeviation", (f) => f.maximum_deviation, 1],
  ["meanDeviation", (f) => f.mean_deviation, 1],
  ["thickness", (f) => f.maximum_thickness_factor, 2],
  ["coverage", (f) => 100 * f.coverage, 1],
  ["patternArea", (f) => f.pattern_area, 0],
] as const satisfies readonly (readonly [string, (f: DrapingFigures, limit: number) => number, number])[];

/** What to compare the variants by, with those kept for later. */
export function FiguresTable({
  rows,
  lockingAngle,
  onKeep,
  onKeepAll,
  onRestore,
  onRemove,
}: {
  rows: FiguresRow[];
  lockingAngle: number;
  onKeep: () => void;
  onKeepAll: () => void;
  onRestore: (kept: number) => void;
  onRemove: (kept: number) => void;
}) {
  const t = useT();
  const locale = useLocale();
  const limit = Math.min(90, Math.max(0, Math.round(lockingAngle)));
  const columns: ResponsiveTableColumn<FiguresRow>[] = [
    { key: "name", label: t("draping.figure.name"), render: (row) => row.name, value: (row) => row.name },
    ...FIGURES.map(([key, of, decimals]) => ({
      key,
      label: key === "shareAbove" ? t("draping.figure.shareAbove", { angle: `${limit}°` }) : t(`draping.figure.${key}`),
      numeric: true,
      decimals,
      render: (row: FiguresRow) => (row.figures === undefined ? "…" : formatFixed(row.figures && of(row.figures, limit), decimals, locale)),
      value: (row: FiguresRow) => (row.figures ? of(row.figures, limit) : null),
    })),
  ];
  const shown: ResponsiveTableColumn<FiguresRow>[] = rows.some((r) => r.kept !== undefined)
    ? [
        ...columns,
        {
          key: "actions",
          label: t("draping.row.actions"),
          render: ({ kept, name }) =>
            kept !== undefined && (
              <span className="draping-row-actions">
                <button type="button" className="icon-button" title={t("draping.restore.tip")} aria-label={`${t("draping.restore")}: ${name}`} onClick={() => onRestore(kept)}>
                  <RotateCcw size={16} aria-hidden="true" />
                </button>
                <button type="button" className="icon-button" title={t("draping.remove")} aria-label={`${t("draping.remove")}: ${name}`} onClick={() => onRemove(kept)}>
                  <Trash2 size={16} aria-hidden="true" />
                </button>
              </span>
            ),
        },
      ]
    : columns;
  const title = t("draping.figures");
  return (
    <Panel
      className="draping-figures"
      title={
        <>
          {title}
          <Info about={title}>
            <dl className="draping-explained">
              {FIGURES.map(([key]) => (
                <div key={key}>
                  <dt>{key === "shareAbove" ? t("draping.figure.shareAbove", { angle: `${limit}°` }) : t(`draping.figure.${key}`)}</dt>
                  <dd>{t(`draping.figure.${key}.tip`)}</dd>
                </div>
              ))}
            </dl>
          </Info>
        </>
      }
      tools={<TableActions table={() => recordsTableModel(title, columns, rows)} name={title} />}
    >
      <div className="draping-keep">
        <button type="button" onClick={onKeep}>
          {t("draping.keep")}
        </button>
        <button type="button" onClick={onKeepAll} title={t("draping.all.tip")}>
          {t("draping.all")}
        </button>
      </div>
      <ResponsiveTable
        variant="records"
        columns={shown}
        rows={rows}
        rowKey={(row) => row.id}
        rowClassName={(row) => (row.kept === undefined ? "draping-shown-row" : undefined)}
        cardSummary={(row) => (
          <span className="draping-card-summary">
            <span>{row.name}</span>
            <span className="num">{row.figures ? `${formatFixed(row.figures.maximum_shear, 1, locale)}°` : row.figures === undefined ? "…" : "–"}</span>
          </span>
        )}
      />
    </Panel>
  );
}
