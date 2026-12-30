// The colour scale of a draping, as in eLamX: Quantity.java and ScaleBar.java.
// The cells are coloured by the core with the same colours (draping/net.rs).
import type { DrapingFigures } from "../generated/DrapingFigures";
import type { DrapingQuantity } from "../generated/DrapingQuantity";

const LIGHT_BLUE = "#e3eef9";
const DARK_BLUE = "#1d4f91";
const ORANGE = "#f59b2d";
const BROWN = "#7a2e00";
const NEUTRAL = "#f4f2ee";
const RUST = "#c4570a";
/** Ends of the scale for deviations; larger ones take the colour of the end. */
const LIMITS = [2, 5, 10, 20, 45];

/** Where the scale ends for deviations of at most `maximum` degrees. */
export function deviationLimit(maximum: number): number {
  return LIMITS.find((limit) => maximum <= limit) ?? LIMITS[LIMITS.length - 1];
}

/** What the core needs to colour the cells: one scale for all nets shown. */
export function scaleLimit(quantity: DrapingQuantity, lockingAngle: number, figures: readonly DrapingFigures[]): number {
  return quantity === "shear" ? lockingAngle : deviationLimit(Math.max(0, ...figures.map((f) => f.maximum_deviation)));
}

export interface DrapingScale {
  gradient: string;
  /** Where along the bar, 0 to 1, and which angle. */
  marks: { at: number; angle: number; kind: "plain" | "locking" | "below" | "above" }[];
}

/** The bar for `quantity`; `maximum` is the largest shear angle shown. */
export function drapingScale(quantity: DrapingQuantity, limit: number, maximum: number): DrapingScale {
  if (quantity !== "shear") {
    return {
      gradient: `linear-gradient(to right, ${DARK_BLUE}, ${NEUTRAL}, ${RUST})`,
      marks: [-1, -0.5, 0, 0.5, 1].map((part) => ({
        at: (part + 1) / 2,
        angle: part * limit,
        kind: part === -1 ? "below" : part === 1 ? "above" : "plain",
      })),
    };
  }
  // To the next full ten, and always a little beyond the locking angle.
  const end = Math.min(90, 10 * Math.ceil(Math.max(maximum, limit + 5) / 10));
  const at = limit / end;
  const percent = `${(100 * at).toFixed(2)}%`;
  // The scale of the colours goes on to 90 degrees, the bar only to its end.
  const last = `color-mix(in srgb, ${BROWN} ${((100 * (end - limit)) / Math.max(1, 90 - limit)).toFixed(1)}%, ${ORANGE})`;
  const marks: DrapingScale["marks"] = [
    { at: 0, angle: 0, kind: "plain" },
    { at: at / 2, angle: limit / 2, kind: "plain" },
    { at, angle: limit, kind: "locking" },
  ];
  // The last number gives way where it would cover the locking angle.
  if (at < 0.75) marks.push({ at: 1, angle: end, kind: "plain" });
  return { gradient: `linear-gradient(to right, ${LIGHT_BLUE}, ${DARK_BLUE} ${percent}, ${ORANGE} ${percent}, ${last})`, marks };
}
