import type { MaterialDto } from "../types";

/** Where the strengths between the plies stand in a material. */
export const INTERLAMINAR_KEYS = { r13: "interlaminar.r13", r23: "interlaminar.r23", r33t: "interlaminar.r33t" } as const;

/** The strengths a series of tests can give, by the core's names. */
export const TEST_STRENGTHS = [
  { id: "r_par_ten", symbol: "R∥,t" },
  { id: "r_par_com", symbol: "R∥,c" },
  { id: "r_nor_ten", symbol: "R⊥,t" },
  { id: "r_nor_com", symbol: "R⊥,c" },
  { id: "r_shear", symbol: "R∥⊥" },
  { id: "r13", symbol: "R13" },
  { id: "r23", symbol: "R23" },
  { id: "r33t", symbol: "R33,t" },
] as const;
/** The strengths' names, as the page of the material has them. */
export const strengthSymbol = (id: TestStrength, locale: "en" | "de") => {
  const { symbol } = TEST_STRENGTHS.find((s) => s.id === id)!;
  return locale === "de" ? symbol.replace(",t", ",z").replace(",c", ",d") : symbol;
};
export type TestStrength = (typeof TEST_STRENGTHS)[number]["id"];

export function strengthOf(material: MaterialDto, id: TestStrength): number {
  return id in INTERLAMINAR_KEYS
    ? (material.additional_values[INTERLAMINAR_KEYS[id as keyof typeof INTERLAMINAR_KEYS]] ?? 0)
    : material[id as Exclude<TestStrength, keyof typeof INTERLAMINAR_KEYS>];
}
