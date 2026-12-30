// Why a ply has no reserve factor. The core says it as a `note`; without a
// sentence the reader would only see that a number is missing.

import type { ReserveFactorNote } from "./generated/ReserveFactorNote";
import type { MessageKey } from "../i18n";
import { criterionName, type LayerResultDto } from "./types";

type Translate = (key: MessageKey, values?: Record<string, string | number>) => string;

const STRENGTHS = { par_ten: "R∥,t", par_com: "R∥,c", nor_ten: "R⊥,t", nor_com: "R⊥,c", shear: "R∥⊥" } as const;

export function noteText(note: ReserveFactorNote, t: Translate): string {
  switch (note.kind) {
    case "missing_strengths":
      return t("reserveNote.missing_strengths", { list: note.strengths.map((s) => STRENGTHS[s]).join(", ") });
    case "invalid_parameter":
      return t(note.zero_allowed ? "reserveNote.negative_parameter" : "reserveNote.invalid_parameter", {
        // The last part of the Java name is the parameter's own.
        name: note.key.split(".").pop() ?? note.key,
        value: note.value,
      });
    case "invalid_biaxial_strength":
    case "invalid_fracture_angle":
    case "invalid_slope":
      return t(`reserveNote.${note.kind}`, { value: Number(note.value.toPrecision(4)) });
    default:
      return t(`reserveNote.${note.kind}`);
  }
}

/** One line per reason, with the plies it concerns. */
export function reserveFactorNotes(layers: LayerResultDto[], t: Translate): string[] {
  const plies = new Map<string, Set<number>>();
  for (const layer of layers) {
    const surfaces = layer.by_criterion.length
      ? layer.by_criterion.flatMap((c) => [c.rr_lower, c.rr_upper].map((rf) => ({ criterion: c.criterion, rf })))
      : [
          { criterion: layer.governing_lower, rf: layer.rr_lower },
          { criterion: layer.governing_upper, rf: layer.rr_upper },
        ];
    for (const { criterion, rf } of surfaces) {
      if (!rf.note) continue;
      const line = `${criterionName(criterion, t)}: ${noteText(rf.note, t)}`;
      plies.set(line, (plies.get(line) ?? new Set()).add(layer.layer_number));
    }
  }
  return [...plies].map(([line, numbers]) => t("reserveNote.line", { plies: [...numbers].join(", "), line }));
}
