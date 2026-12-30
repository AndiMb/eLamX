// Texts of one area; every key starts with "testEvaluation.".
export const en = {
  "testEvaluation.label": "Test evaluation",
  "testEvaluation.description": "Material values and their scatter from coupon tests",
} as const;

export const de: Record<keyof typeof en, string> = {
  "testEvaluation.label": "Versuchsauswertung",
  "testEvaluation.description": "Werkstoffkennwerte und ihre Streuung aus Probenversuchen",
};
