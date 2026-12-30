// Texts of one area; every key starts with "sandwich.".
export const en = {
  "sandwich.label": "Sandwich panel",
  "sandwich.description": "Stresses, wrinkling and shear crimping of two face sheets on a core",
} as const;

export const de: Record<keyof typeof en, string> = {
  "sandwich.label": "Sandwich",
  "sandwich.description": "Spannungen, Knittern und Schubknittern zweier Deckschichten auf einem Kern",
};
