import { useRef } from "react";
import { useChartColors } from "../../lib/chartColors";
import { gapPath } from "../../lib/chartPath";
import type { TableModel } from "../../lib/export/table";
import { formatSignificant } from "../../lib/numberFormat";
import { useChartWidth } from "../../lib/useChartWidth";
import { useLocale } from "../../i18n";
import { ChartSnapshotButton } from "../charts/ChartSnapshotButton";

export interface XYSeries {
  label: string;
  points: readonly (readonly [number, number])[];
  /** Position in the palette. */
  color: number;
  /** Single values instead of a line. */
  dots?: boolean;
}

/** A line across the plot at one value of an axis. */
export interface XYMark {
  axis: "x" | "y";
  value: number;
  label?: string;
  color?: number;
}

const HEIGHT = 260;
const MARGIN = { top: 14, right: 16, bottom: 42, left: 60 };
const PLOT_H = HEIGHT - MARGIN.top - MARGIN.bottom;

/** Round steps from below `low` to above `high`. */
function axisTicks(low: number, high: number, count: number): number[] {
  const raw = (high - low) / Math.max(1, count);
  const magnitude = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * magnitude).find((s) => s >= raw * (1 - 1e-9)) ?? raw;
  const first = Math.ceil(low / step - 1e-9);
  const ticks: number[] = [];
  for (let k = first; k * step <= high + step * 1e-9; k++) ticks.push(k * step);
  return ticks;
}

function range(values: readonly number[], pad: number): [number, number] {
  let low = Math.min(...values);
  let high = Math.max(...values);
  if (!(high - low > 1e-12 * Math.max(Math.abs(low), Math.abs(high)))) {
    const half = Math.abs(low) * 0.1 || 1;
    low -= half;
    high += half;
  }
  return [low - (high - low) * pad, high + (high - low) * pad];
}

/** Curves over a common axis: one chart for all the details, whichever way
 *  round their axes are. */
export function XYChart({
  series,
  marks = [],
  xLabel,
  yLabel,
  title,
  name,
  zero = "y",
  tightX = true,
  data,
}: {
  series: readonly XYSeries[];
  marks?: readonly XYMark[];
  xLabel: string;
  yLabel: string;
  title: string;
  /** File name of a saved picture. */
  name: string;
  /** Which axes show their zero. */
  zero?: "x" | "y" | "none";
  /** Whether the curves reach both ends of the plot. */
  tightX?: boolean;
  data: () => TableModel | null;
}) {
  const locale = useLocale();
  const colors = useChartColors();
  const svg = useRef<SVGSVGElement>(null);
  const { ref, width } = useChartWidth(560);
  const plotW = width - MARGIN.left - MARGIN.right;

  const of = (axis: 0 | 1) => [
    ...series.flatMap((s) => s.points.map((p) => p[axis])).filter(Number.isFinite),
    ...marks.filter((m) => m.axis === (axis === 0 ? "x" : "y")).map((m) => m.value),
  ];
  const xs = of(0);
  const ys = of(1);
  if (xs.length === 0 || ys.length === 0) return null;
  const [x0, x1] = range(zero === "x" ? [...xs, 0] : xs, tightX ? 0 : 0.06);
  const [y0, y1] = range(zero === "y" ? [...ys, 0] : ys, 0.05);
  const px = (x: number) => MARGIN.left + ((x - x0) / (x1 - x0)) * plotW;
  const py = (y: number) => MARGIN.top + PLOT_H - ((y - y0) / (y1 - y0)) * PLOT_H;
  const show = (v: number) => formatSignificant(v, 4, locale);
  const color = (i: number) => colors.series[i % colors.series.length];

  return (
    <div className="chart viz">
      <div ref={ref}>
        <svg ref={svg} className="chart-svg" viewBox={`0 0 ${width} ${HEIGHT}`} width="100%" role="img" aria-label={title}>
          {axisTicks(x0, x1, Math.max(2, Math.floor(plotW / 90))).map((x, i) => (
            <g key={i}>
              <line x1={px(x)} x2={px(x)} y1={MARGIN.top} y2={MARGIN.top + PLOT_H} className={x === 0 ? "chart-axis" : "chart-gridline"} />
              <text x={px(x)} y={MARGIN.top + PLOT_H + 16} textAnchor="middle">
                {show(x)}
              </text>
            </g>
          ))}
          {axisTicks(y0, y1, 5).map((y, i) => (
            <g key={i}>
              <line x1={MARGIN.left} x2={MARGIN.left + plotW} y1={py(y)} y2={py(y)} className={y === 0 ? "chart-axis" : "chart-gridline"} />
              <text x={MARGIN.left - 6} y={py(y) + 4} textAnchor="end">
                {show(y)}
              </text>
            </g>
          ))}
          <text x={MARGIN.left + plotW / 2} y={HEIGHT - 6} textAnchor="middle">
            {xLabel}
          </text>
          <text transform={`translate(12 ${MARGIN.top + PLOT_H / 2}) rotate(-90)`} textAnchor="middle">
            {yLabel}
          </text>
          {marks.map((mark, i) => {
            const across = mark.axis === "x";
            const at = across ? px(mark.value) : py(mark.value);
            const stroke = mark.color === undefined ? "var(--text-muted)" : color(mark.color);
            return (
              <g key={`${mark.axis}${i}`}>
                <line
                  x1={across ? at : MARGIN.left}
                  x2={across ? at : MARGIN.left + plotW}
                  y1={across ? MARGIN.top : at}
                  y2={across ? MARGIN.top + PLOT_H : at}
                  stroke={stroke}
                  strokeDasharray="5 3"
                />
                {mark.label && (
                  <text x={across ? at + 4 : MARGIN.left + plotW} y={across ? MARGIN.top + 10 : at - 4} textAnchor={across ? "start" : "end"}>
                    {mark.label}
                  </text>
                )}
              </g>
            );
          })}
          {/* By their place: two may have the same name. */}
          {series.map((s, n) =>
            s.dots ? (
              s.points.map(([x, y], i) => <circle key={`${n}-${i}`} cx={px(x)} cy={py(y)} r={3.5} fill={color(s.color)} />)
            ) : (
              <path
                key={n}
                d={gapPath(s.points.length, (i) => {
                  const [x, y] = s.points[i];
                  return Number.isFinite(x) && Number.isFinite(y) ? [px(x), py(y)] : null;
                })}
                fill="none"
                stroke={color(s.color)}
                strokeWidth={1.75}
              />
            ),
          )}
        </svg>
      </div>
      {series.length > 1 && (
        <div className="details-legend">
          {series.map((s, n) => (
            <span key={n}>
              <i style={{ borderColor: color(s.color) }} /> {s.label}
            </span>
          ))}
        </div>
      )}
      <div className="chart-actions">
        <ChartSnapshotButton target={svg} name={name} title={title} data={data} />
      </div>
    </div>
  );
}
