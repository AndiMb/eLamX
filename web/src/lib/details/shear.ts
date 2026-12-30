// The table of the shear between the plies, on the page and in the report.
import { withoutLengthNoise } from "../numberFormat";
import type { DetailT } from "../../i18n/details";
import type { InterlaminarResult } from "../generated/InterlaminarResult";

export function shearTable(result: InterlaminarResult, angles: readonly number[], t: DetailT) {
  return {
    title: t("strength.shear"),
    columns: [
      { key: "nr", label: t("layers.column.nr") },
      { key: "angle", label: t("layers.column.angle"), category: "angle" as const },
      { key: "t13", label: "max τ13", category: "stress" as const },
      { key: "t23", label: "max τ23", category: "stress" as const },
      { key: "rf", label: "RF", category: "reserveFactor" as const },
      { key: "z", label: "z", category: "thickness" as const },
    ],
    rows: result.plies.map((ply, i) => [
      ply.layer_number,
      angles[i] ?? null,
      ply.tau_13.extreme,
      ply.tau_23.extreme,
      ply.reserve_factor,
      ply.critical_z === null ? null : withoutLengthNoise(ply.critical_z),
    ]),
  };
}
