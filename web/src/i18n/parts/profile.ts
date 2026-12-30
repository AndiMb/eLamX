// Texts of one area; every key starts with "profile.".
export const en = {
  "profile.label": "Profile",
  "profile.description": "Stiffnesses of a beam cross-section made of this laminate",
} as const;

export const de: Record<keyof typeof en, string> = {
  "profile.label": "Profil",
  "profile.description": "Steifigkeiten eines Balkenquerschnitts aus diesem Laminat",
};
