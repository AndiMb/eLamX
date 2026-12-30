// Texts of one area; every key starts with "rawData.".
export const en = {
  "rawData.rowsCut": "{shown} of {count} rows shown; the saved files are complete.",
  "rawData.preparing": "The raw data is being put together …",
  "rawData.progress": "The raw data is being calculated … {percent} %",
  "rawData.failed": "The raw data could not be put together: {message}",
  "rawData.notes": "Notes",
  "rawData.single": "Single values",
} as const;

export const de: Record<keyof typeof en, string> = {
  "rawData.rowsCut": "{shown} von {count} Zeilen angezeigt; die gespeicherten Dateien sind vollständig.",
  "rawData.preparing": "Die Rohdaten werden zusammengestellt …",
  "rawData.progress": "Die Rohdaten werden berechnet … {percent} %",
  "rawData.failed": "Die Rohdaten ließen sich nicht zusammenstellen: {message}",
  "rawData.notes": "Hinweise",
  "rawData.single": "Einzelwerte",
};
