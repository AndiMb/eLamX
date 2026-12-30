import { expect, it } from "vitest";
import { de } from "../i18n/de";
import type { MessageKey } from "../i18n";
import type { LayerResultDto } from "./types";
import { reserveFactorNotes } from "./reserveFactorNotes";

const t = (key: MessageKey, values: Record<string, string | number> = {}) =>
  de[key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name]));

it("names the plies without a reserve factor once per reason", () => {
  const layer = (layer_number: number, note?: object) =>
    ({
      layer_number,
      by_criterion: [],
      governing_lower: "tsai_hill",
      governing_upper: "tsai_hill",
      rr_lower: { note },
      rr_upper: { note },
    }) as unknown as LayerResultDto;
  const several = {
    ...layer(6),
    by_criterion: [{ id: "puck", rr_lower: { note: { kind: "invalid_fracture_angle", value: 91.23456 } }, rr_upper: {} }],
  } as unknown as LayerResultDto;
  const missing = { kind: "missing_strengths", strengths: ["par_ten", "shear"] };
  expect(reserveFactorNotes([layer(1), layer(2, missing), layer(4, missing), layer(5, { kind: "open_surface" }), several], t)).toEqual([
    "Lage 2, 4, Tsai-Hill: kein Reservefaktor, diese Festigkeiten fehlen: R∥,t, R∥⊥.",
    "Lage 5, Tsai-Hill: kein Reservefaktor, die Versagensfläche ist mit diesen Festigkeiten nicht geschlossen.",
    "Lage 6, Puck: kein Reservefaktor, der Winkel der Bruchebene 91.23° muss zwischen 0° und 90° liegen.",
  ]);
});
