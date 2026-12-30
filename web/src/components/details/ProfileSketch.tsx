import type { ProfileInput } from "../../lib/generated/ProfileInput";
import type { ProfileResult } from "../../lib/generated/ProfileResult";
import { useChartWidth } from "../../lib/useChartWidth";
import { useDetailT } from "../../i18n/details";
import { HAS_TOP, HAS_BOTTOM } from "./results";

const MARGIN = 34;
const MAX_HEIGHT = 300;

/** The section to scale, with its center of gravity and the wall that decides. */
export function ProfileSketch({ input, result }: { input: ProfileInput; result: ProfileResult }) {
  const t = useDetailT();
  const { ref, width } = useChartWidth(320);
  const { walls, critical } = result;
  const reach = Math.max(...walls.map((w) => w.thickness)) / 2;
  const ys = walls.flatMap((w) => [w.y1, w.y2]);
  const zs = walls.flatMap((w) => [w.z1, w.z2]);
  const [left, right] = [Math.min(...ys) - reach, Math.max(...ys) + reach];
  const [low, high] = [Math.min(...zs) - reach, Math.max(...zs) + reach];
  const scale = Math.min((width - 2 * MARGIN) / (right - left), (MAX_HEIGHT - 2 * MARGIN) / (high - low));
  const height = (high - low) * scale + 2 * MARGIN;
  const x = (y: number) => width / 2 + (y - (left + right) / 2) * scale;
  const y = (z: number) => MARGIN + (high - z) * scale;
  const deciding = critical && critical.check !== "column" ? critical.part : null;

  return (
    <div ref={ref}>
      <svg className="details-sketch" viewBox={`0 0 ${width} ${height}`} role="img" aria-label={t("profile.sketch")}>
        {walls.map((wall) => {
          const [x1, y1, x2, y2] = [x(wall.y1), y(wall.z1), x(wall.y2), y(wall.z2)];
          const length = Math.hypot(x2 - x1, y2 - y1) || 1;
          const half = Math.max(1, (wall.thickness * scale) / 2);
          const [nx, ny] = [(-(y2 - y1) / length) * half, ((x2 - x1) / length) * half];
          return (
            <polygon
              key={wall.part}
              className={wall.part === deciding ? "plate deciding" : "plate"}
              points={[
                [x1 + nx, y1 + ny],
                [x2 + nx, y2 + ny],
                [x2 - nx, y2 - ny],
                [x1 - nx, y1 - ny],
              ]
                .map((p) => p.join(","))
                .join(" ")}
            />
          );
        })}
        <path className="guide" d={`M${x(result.y) - 7},${y(result.z)}h14M${x(result.y)},${y(result.z) - 7}v14`} />
        <text x={x(result.y) + 9} y={y(result.z) - 4}>
          S
        </text>
        {HAS_TOP.includes(input.shape) && (
          <text x={width / 2} y={MARGIN - 10} textAnchor="middle">
            {t("profile.profileSketch.top")}
          </text>
        )}
        {HAS_BOTTOM.includes(input.shape) && (
          <text x={width / 2} y={height - MARGIN + 18} textAnchor="middle">
            {t("profile.profileSketch.bottom")}
          </text>
        )}
        <path className="guide" d={`M${x(right) + 6},${y(Math.max(...zs))}h8m-4,0V${y(Math.min(...zs))}m-4,0h8`} />
        <text x={x(right) + 16} y={height / 2 + 4}>
          h
        </text>
        <path className="guide" d={`M8,${height - 8}h18M8,${height - 8}v-18`} />
        <text x={30} y={height - 4}>
          y
        </text>
        <text x={4} y={height - 30}>
          z
        </text>
      </svg>
    </div>
  );
}
