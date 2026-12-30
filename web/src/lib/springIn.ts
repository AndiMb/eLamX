import type { Locale, useT } from "../i18n";
import { formatSignificant } from "./numberFormat";
import type { SpringInResponse } from "./types";

type Translate = ReturnType<typeof useT>;

/** What happens to the corner, in words. The model counts how far the bend
 *  turns; a drawing and an angle gauge give the inner angle, which shrinks as
 *  the turn grows. */
export function cornerChange(result: SpringInResponse, t: Translate, locale: Locale): { change: string; inner: string } {
  const by = `${formatSignificant(Math.abs(result.delta_angle), 4, locale)}°`;
  const direction = result.delta_angle > 0 ? "closes" : result.delta_angle < 0 ? "opens" : "keeps";
  return {
    change: t(`parts.springIn.${direction}`, { angle: by }),
    inner: `${formatSignificant(180 - result.final_angle, 5, locale)}°`,
  };
}
