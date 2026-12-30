// Texts of one area; every key starts with "draping.".
export const en = {
  "draping.label": "Draping",
  "draping.description": "How a woven ply shears over a curved surface",
} as const;

export const de: Record<keyof typeof en, string> = {
  "draping.label": "Drapierung",
  "draping.description": "Wie sich ein Gewebe auf einer gekrümmten Fläche verschiebt",
};
