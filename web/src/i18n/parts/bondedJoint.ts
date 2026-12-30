// Texts of one area; every key starts with "bondedJoint.".
export const en = {
  "bondedJoint.label": "Bonded joint",
  "bondedJoint.description": "Shear and peel stresses along an adhesive layer",
} as const;

export const de: Record<keyof typeof en, string> = {
  "bondedJoint.label": "Klebverbindung",
  "bondedJoint.description": "Schub- und Schälspannungen entlang einer Klebschicht",
};
