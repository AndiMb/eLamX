// Texts of one area; every key starts with "rawData.".
export const en = {
  "rawData.quantities": "Quantities",
  "rawData.answer": "Answer",
  "rawData.single": "Single values",
  "rawData.symbol": "Symbol",
  "rawData.per": "By {axis}",
  "rawData.units": "In the units of the core: mm, N, MPa, t, K. Core {version}, as eLamX {java}.",
  "rawData.large": "Include system matrices and all eigenvectors",
  "rawData.large.hint": "Files can reach tens of megabytes.",
  "rawData.computing": "Collecting the raw data …",
  "rawData.progress": "The raw data is being calculated … {percent} %",
  "rawData.again": "The search runs once more for this and takes as long as before. Closing stops it.",
  "rawData.failed": "The raw data could not be collected: {message}",
  "rawData.cut": "Shown: {rows} of {allRows} rows, {columns} of {allColumns} columns. Copy, CSV and JSON have all of them.",
} as const;

export const de: Record<keyof typeof en, string> = {
  "rawData.quantities": "Größen",
  "rawData.answer": "Antwort",
  "rawData.single": "Einzelwerte",
  "rawData.symbol": "Formelzeichen",
  "rawData.per": "Je {axis}",
  "rawData.units": "In den Einheiten des Rechenkerns: mm, N, MPa, t, K. Kern {version}, Stand eLamX {java}.",
  "rawData.large": "Systemmatrizen und alle Eigenvektoren mit ausgeben",
  "rawData.large.hint": "Die Dateien können mehrere zehn Megabyte groß werden.",
  "rawData.computing": "Rohdaten werden zusammengestellt …",
  "rawData.progress": "Die Rohdaten werden berechnet … {percent} %",
  "rawData.again": "Dafür läuft die Suche noch einmal und dauert so lange wie zuvor. Schließen bricht sie ab.",
  "rawData.failed": "Die Rohdaten ließen sich nicht zusammenstellen: {message}",
  "rawData.cut": "Angezeigt: {rows} von {allRows} Zeilen, {columns} von {allColumns} Spalten. Kopieren, CSV und JSON enthalten alles.",
};
