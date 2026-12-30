import { drapingScale } from "../../lib/draping/scale";
import type { DrapingQuantity } from "../../lib/generated/DrapingQuantity";
import { formatFixed } from "../../lib/numberFormat";
import { useLocale, useT } from "../../i18n";

/** The bar that says which colour is which angle. */
export function DrapingScale({ quantity, limit, maximum }: { quantity: DrapingQuantity; limit: number; maximum: number }) {
  const t = useT();
  const locale = useLocale();
  const { gradient, marks } = drapingScale(quantity, limit, maximum);
  const degrees = (v: number) => `${formatFixed(v, Number.isInteger(v) ? 0 : 1, locale)}°`;
  const title = t(`draping.quantity.${quantity}`);
  return (
    <div className="draping-scale" role="img" aria-label={`${title}: ${degrees(marks[0].angle)} … ${degrees(marks[marks.length - 1].angle)}`}>
      <span className="draping-scale-title">{title}</span>
      <span className="draping-scale-bar" style={{ background: gradient }} />
      <span className="draping-scale-marks">
        {marks.map((mark, i) => (
          <span
            key={mark.at}
            className={i === 0 ? "first" : i === marks.length - 1 && mark.at > 0.85 ? "last" : undefined}
            style={{ left: `${100 * mark.at}%` }}
          >
            {mark.kind === "locking"
              ? t("draping.scale.locking", { angle: degrees(mark.angle) })
              : `${mark.kind === "below" ? "≤ " : mark.kind === "above" ? "≥ " : ""}${degrees(mark.angle)}`}
          </span>
        ))}
      </span>
    </div>
  );
}
