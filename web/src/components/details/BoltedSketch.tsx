import type { BoltedJointInput } from "../../lib/generated/BoltedJointInput";
import { formatSignificant } from "../../lib/numberFormat";
import { useChartWidth } from "../../lib/useChartWidth";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";

const PLATE = 11;

/** The joint from above and from the side, to scale in its plane: a wrong
 *  pitch or edge distance shows at once. Thicknesses are only indicated. */
export function BoltedSketch({
  input,
  loads,
  critical,
}: {
  input: BoltedJointInput;
  loads: readonly number[] | null;
  /** The bolt with the smallest reserve factor, from 1. */
  critical: number | null;
}) {
  const t = useDetailT();
  const locale = useLocale();
  const { ref, width } = useChartWidth(560);
  const { bolts, diameter: d, pitch_width: w, pitch_length: s, edge_distance: e } = input;
  if (![d, w, e, bolts > 1 ? s : 1].every((v) => v > 0)) return null;

  const row = (bolts - 1) * s;
  // Both parts go on beyond the joint by a little more than an edge distance.
  const total = row + 2 * e + 2 * Math.max(e, w / 2);
  const arrow = 34;
  const scale = Math.min((width - 2 * arrow) / total, 170 / w);
  const left = (width - total * scale) / 2;
  const first = left + (Math.max(e, w / 2) + e) * scale;
  const x = (i: number) => first + i * s * scale;
  const end = x(bolts - 1) + e * scale;
  const start = x(0) - e * scale;
  const right = left + total * scale;
  const top = 34;
  const depth = w * scale;
  const middle = top + depth / 2;
  const side = top + depth + 30;
  const double = input.shear_planes === 2;
  const own = side + (double ? PLATE : 0);
  const height = own + 2 * PLATE + 24;
  const push = (input.load ?? 0) < 0;
  const r = Math.max(2.5, (d * scale) / 2);
  const force = (at: number, outward: -1 | 1) => {
    const [tail, tip] = push ? [at + outward * 28, at + outward * 4] : [at + outward * 4, at + outward * 28];
    const back = Math.sign(tail - tip) * 6;
    return (
      <g>
        <path className="guide" d={`M${tail},${middle}H${tip}M${tip + back},${middle - 4}L${tip},${middle}L${tip + back},${middle + 4}`} />
        <text x={at + outward * 16} y={middle - 9} textAnchor="middle">
          P
        </text>
      </g>
    );
  };
  const measure = (from: number, to: number, text: string) => (
    <g>
      <path className="guide" d={`M${from},${top - 4}V${top - 16}M${to},${top - 4}V${top - 16}M${from},${top - 12}H${to}`} />
      <text x={(from + to) / 2} y={top - 17} textAnchor="middle">
        {text}
      </text>
    </g>
  );
  // Side by side only where they fit; the table has them all.
  const named = loads !== null && (bolts === 1 || s * scale > 58);

  return (
    <div ref={ref}>
      <svg className="details-sketch" viewBox={`0 0 ${width} ${height}`} role="img" aria-label={t("bolted.sketch")}>
        <rect className="plate other" x={start} y={top} width={right - start} height={depth} />
        <rect className="plate" x={left} y={top} width={end - left} height={depth} />
        {force(left, -1)}
        {force(right, 1)}
        {bolts > 1 && measure(x(bolts - 2), x(bolts - 1), "s")}
        {measure(x(bolts - 1), end, "e")}
        <text x={left + 6} y={middle + 4}>
          w
        </text>

        {double && <rect className="plate other" x={start} y={side} width={right - start} height={PLATE} />}
        <rect className="plate" x={left} y={own} width={end - left} height={PLATE} />
        <rect className="plate other" x={start} y={own + PLATE} width={right - start} height={PLATE} />
        {Array.from({ length: bolts }, (_, i) => (
          <g key={i}>
            <circle className={critical === i + 1 ? "bolt critical" : "bolt"} cx={x(i)} cy={middle} r={r} />
            <text x={x(i)} y={middle - r - 5} textAnchor="middle">
              {i + 1}
            </text>
            {named && depth / 2 > r + 16 && (
              <text x={x(i)} y={middle + r + 14} textAnchor="middle">
                {formatSignificant(loads[i], 4, locale)} N
              </text>
            )}
            <rect className={critical === i + 1 ? "bolt critical" : "bolt"} x={x(i) - r} y={side - 4} width={2 * r} height={own + 2 * PLATE - side + 8} />
          </g>
        ))}
        <text x={left} y={height - 4}>
          {t("joints.sketch.part1")}
        </text>
        <text x={right} y={height - 4} textAnchor="end">
          {t(double ? "joints.sketch.part2.double" : "joints.sketch.part2")}
        </text>
      </svg>
    </div>
  );
}
