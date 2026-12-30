// Editing a laminate as a whole: by its notation, by one key per ply, and by
// the properties its plies share. Pure, on the stored configuration.
import { normalizeLayerAngle, type Layup } from "./angleStack";
import { DEFAULT_CRITERION_ID, type LayerRow } from "./constants";
import type { CriterionId } from "./types";
import type { LaminateConfig } from "../store/laminateAtoms";

export interface NewPlies {
  newId: () => string;
  /** The name of the ply at this 0-based place. */
  plyName: (index: number) => string;
  /** For a laminate without plies, which has none to take these from. */
  materialId: string;
}

const FIRST_THICKNESS = 0.125;

function plyLike(template: LayerRow | undefined, angle: number, index: number, options: NewPlies): LayerRow {
  return {
    thickness: template?.thickness ?? FIRST_THICKNESS,
    materialId: template?.materialId ?? options.materialId,
    criterionId: template?.criterionId ?? DEFAULT_CRITERION_ID,
    ...(template?.extraCriteria ? { extraCriteria: template.extraCriteria } : {}),
    ...(template?.criterionLevel !== undefined ? { criterionLevel: template.criterionLevel } : {}),
    ...(template?.extraLevels ? { extraLevels: template.extraLevels } : {}),
    id: options.newId(),
    name: options.plyName(index),
    angle,
  };
}

/** The laminate with the stack its notation says. A ply that stays in place
 *  keeps everything but its angle; a new one is like the last there was. */
export function applyLayup(config: LaminateConfig, layup: Layup, options: NewPlies): LaminateConfig {
  const template = config.layers.at(-1);
  return {
    ...config,
    symmetric: layup.symmetric,
    withMiddleLayer: layup.symmetric && layup.withMiddleLayer,
    layers: layup.angles.map((raw, i) => {
      const angle = normalizeLayerAngle(raw);
      const existing = config.layers[i];
      return existing ? { ...existing, angle } : plyLike(template, angle, i, options);
    }),
  };
}

/** Plies added at the end of the defined stack. */
export function appendPlies(config: LaminateConfig, angles: readonly number[], options: NewPlies): LaminateConfig {
  const template = config.layers.at(-1);
  const start = config.layers.length;
  return {
    ...config,
    layers: [
      ...config.layers,
      ...angles.map((angle, i) => plyLike(template, normalizeLayerAngle(angle), start + i, options)),
    ],
  };
}

export function dropLastPly(config: LaminateConfig): LaminateConfig {
  return { ...config, layers: config.layers.slice(0, -1) };
}

/** What all plies have in common; null where they differ or there are none. */
export function sharedPlyProperties(layers: readonly LayerRow[]): {
  materialId: string | null;
  thickness: number | null;
  criterionId: CriterionId | null;
} {
  const shared = <T,>(read: (l: LayerRow) => T): T | null =>
    layers.length > 0 && layers.every((l) => read(l) === read(layers[0])) ? read(layers[0]) : null;
  return {
    materialId: shared((l) => l.materialId),
    thickness: shared((l) => l.thickness),
    criterionId: shared((l) => l.criterionId),
  };
}
