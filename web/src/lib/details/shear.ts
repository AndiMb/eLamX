// The shear between the plies next to the strength of the plies: what the page,
// its head and the report say about a load case with transverse forces.
import { withoutLengthNoise } from "../numberFormat";
import type { DetailT } from "../../i18n/details";
import type { InterlaminarPly } from "../generated/InterlaminarPly";
import type { InterlaminarResult } from "../generated/InterlaminarResult";
import type { StrengthVerdict } from "../strengthVerdict";

export interface ShearVerdict {
  /** "Holds" only if the plies and the shear between them were both checked. */
  state: "holds" | "fails" | "unknown";
  /** The smaller reserve factor of the two, null if neither is known. */
  reserve: number | null;
  /** The ply whose shear governs, null where the plies themselves do. */
  shear: InterlaminarPly | null;
  strengthMissing: boolean;
}

export function shearVerdict(plies: StrengthVerdict, { plies: between }: InterlaminarResult): ShearVerdict {
  // The known ones of a result with gaps too: a certain failure is enough. Of
  // two plies that share the worst interface, the first.
  const worst = between.reduce<InterlaminarPly | null>(
    (least, ply) => (ply.reserve_factor !== null && ply.reserve_factor < (least?.reserve_factor ?? Infinity) * (1 - 1e-9) ? ply : least),
    null,
  );
  const known = plies.state === "holds" || plies.state === "fails";
  const inPlies = known ? plies.rf.minimal_reserve_factor : null;
  const shear = worst !== null && (inPlies === null || worst.reserve_factor! < inPlies) ? worst : null;
  const reserve = shear ? shear.reserve_factor : inPlies;
  const strengthMissing = between.some((ply) => ply.strength_missing);
  const complete = !strengthMissing && (known || plies.state === "unloaded");
  return {
    state: reserve !== null && reserve < 1 ? "fails" : reserve !== null && complete ? "holds" : "unknown",
    reserve,
    shear,
    strengthMissing,
  };
}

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
