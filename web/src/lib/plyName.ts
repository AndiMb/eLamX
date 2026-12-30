import type { useT } from "../i18n";
import { expandedStack } from "./angleStack";
import type { LaminateConfig } from "../store/laminateAtoms";

/** "Lage 13 (= Lage 4, gespiegelt)": the results count every ply, the layup
 *  of a symmetric laminate lists only the half that is entered. */
export function plyName(
  nr: number,
  config: (Pick<LaminateConfig, "symmetric" | "withMiddleLayer"> & { layers: readonly { thickness: number }[] }) | undefined,
  t: ReturnType<typeof useT>,
): string {
  const entered = config?.layers.length ?? 0;
  if (!config?.symmetric || nr <= entered) return t("ply.name", { nr });
  const { plies } = expandedStack(config.layers.map((l) => l.thickness), true, config.withMiddleLayer);
  return t("ply.name.mirrored", { nr, entered: plies + 1 - nr });
}
