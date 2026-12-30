// Values of a material that cannot be right, or probably are not.
//
// Nothing here stops an input: a material is typed in one value after the
// other, and somebody may know better. It only says which value to look at
// again, beside its field.

import type { MessageKey } from "../i18n";
import type { FibreDto, MatrixMaterialDto, MaterialDto } from "./types";

export interface MaterialCheck<K extends string = string> {
  field: K;
  /** `wrong` cannot be, `missing` is not given, `unusual` is worth a look. */
  level: "wrong" | "missing" | "unusual";
  key: MessageKey;
  /** The bound a value has to stay below, where the text names one. */
  limit?: number;
}

type Stiffness = Pick<MaterialDto, "e_par" | "e_nor" | "nue12" | "g" | "rho">;

const STRENGTHS = [
  ["r_par_ten", "e_par"],
  ["r_par_com", "e_par"],
  ["r_nor_ten", "e_nor"],
  ["r_nor_com", "e_nor"],
  ["r_shear", "g"],
] as const;

// 0.5 to 25 g/cm3: from a foam-like fabric to beyond any metal wire.
const RHO_MIN = 0.5e-9;
const RHO_MAX = 25e-9;
const EXPANSION_MAX = 1e-3;

function density(rho: number): MaterialCheck<"rho">[] {
  if (rho < 0) return [{ field: "rho", level: "wrong", key: "materialPage.check.negative" }];
  if (rho === 0) return [{ field: "rho", level: "missing", key: "materialPage.check.noDensity" }];
  return rho < RHO_MIN || rho > RHO_MAX ? [{ field: "rho", level: "unusual", key: "materialPage.check.density" }] : [];
}

function expansion<K extends string>(values: [K, number][]): MaterialCheck<K>[] {
  return values
    .filter(([, value]) => Math.abs(value) > EXPANSION_MAX)
    .map(([field]) => ({ field, level: "unusual" as const, key: "materialPage.check.expansion" as const }));
}

function stiffness(m: Stiffness): MaterialCheck<keyof Stiffness>[] {
  const checks: MaterialCheck<keyof Stiffness>[] = [];
  for (const field of ["e_par", "e_nor", "g"] as const) {
    if (!(m[field] > 0)) checks.push({ field, level: "wrong", key: "materialPage.check.notPositive" });
  }
  if (m.e_par > 0 && m.e_nor > 0) {
    // 1 - nu12 nu21 > 0 keeps the strain energy positive.
    const limit = Math.sqrt(m.e_par / m.e_nor);
    if (Math.abs(m.nue12) >= limit) checks.push({ field: "nue12", level: "wrong", key: "materialPage.check.nue", limit });
    else if (m.nue12 < 0) checks.push({ field: "nue12", level: "unusual", key: "materialPage.check.nueNegative" });
  }
  return checks;
}

export function materialChecks(m: MaterialDto): MaterialCheck<keyof MaterialDto>[] {
  const checks: MaterialCheck<keyof MaterialDto>[] = [...density(m.rho), ...stiffness(m)];
  // A fabric has two equal moduli, so only a clear difference counts.
  if (m.e_par > 0 && m.e_nor > 1.2 * m.e_par) {
    checks.push({ field: "e_nor", level: "unusual", key: "materialPage.check.swapped" });
  }
  for (const field of ["g13", "g23"] as const) {
    if (m[field] < 0) checks.push({ field, level: "wrong", key: "materialPage.check.negative" });
  }
  checks.push(
    ...expansion([
      ["alpha_t_par", m.alpha_t_par],
      ["alpha_t_nor", m.alpha_t_nor],
    ]),
  );
  for (const [field, modulus] of STRENGTHS) {
    const value = m[field];
    if (value < 0) checks.push({ field, level: "wrong", key: "materialPage.check.negative" });
    // Written so that a strength that is not a number counts as missing.
    else if (!(value > 0)) checks.push({ field, level: "missing", key: "materialPage.check.missingStrength" });
    else if (m[modulus] > 0 && value > 0.1 * m[modulus]) {
      checks.push({ field, level: "unusual", key: "materialPage.check.strengthHigh" });
    } else if (m[modulus] > 0 && value < 1e-4 * m[modulus]) {
      checks.push({ field, level: "unusual", key: "materialPage.check.strengthLow" });
    }
  }
  return checks;
}

export function fibreChecks(f: FibreDto): MaterialCheck<keyof FibreDto>[] {
  return [
    ...density(f.rho),
    ...stiffness(f),
    ...expansion([
      ["alpha_t_par", f.alpha_t_par],
      ["alpha_t_nor", f.alpha_t_nor],
    ]),
  ];
}

export function matrixChecks(m: MatrixMaterialDto): MaterialCheck<keyof MatrixMaterialDto>[] {
  const checks: MaterialCheck<keyof MatrixMaterialDto>[] = [...density(m.rho)];
  if (!(m.e > 0)) checks.push({ field: "e", level: "wrong", key: "materialPage.check.notPositive" });
  if (!(m.nue > -1 && m.nue < 0.5)) checks.push({ field: "nue", level: "wrong", key: "materialPage.check.nueIsotropic" });
  checks.push(...expansion([["alpha", m.alpha]]));
  return checks;
}
