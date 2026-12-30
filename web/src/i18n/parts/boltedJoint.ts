// Texts of one area; every key starts with "boltedJoint.".
export const en = {
  "boltedJoint.label": "Bolted joint",
  "boltedJoint.description": "Bearing, net section and bolt load of this laminate",
} as const;

export const de: Record<keyof typeof en, string> = {
  "boltedJoint.label": "Bolzenverbindung",
  "boltedJoint.description": "Lochleibung, Restquerschnitt und Bolzenlast dieses Laminats",
};
