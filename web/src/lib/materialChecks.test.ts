import { describe, expect, it } from "vitest";
import { defaultFibre, defaultMaterial, defaultMatrix } from "./constants";
import { MATERIAL_CATALOG } from "./materialCatalog";
import { fibreChecks, matrixChecks, materialChecks } from "./materialChecks";
import type { MaterialDto } from "./types";

const of = (patch: Partial<MaterialDto>) =>
  materialChecks({ ...defaultMaterial(), ...patch }).map((c) => `${c.field}:${c.level}`);

describe("values of a material worth a second look", () => {
  it("has nothing to say about the defaults", () => {
    expect(of({})).toEqual([]);
    expect(fibreChecks(defaultFibre("f", "F"))).toEqual([]);
    expect(matrixChecks(defaultMatrix("m", "M"))).toEqual([]);
  });

  it("calls nothing in the database wrong or unusual, only missing", () => {
    for (const entry of MATERIAL_CATALOG) {
      for (const check of materialChecks({ ...defaultMaterial(), ...entry.properties })) {
        expect(check.level, `${entry.name} ${check.field}`).toBe("missing");
        expect(entry.properties[check.field as "rho"], entry.name).toBe(0);
      }
    }
  });

  it("marks what cannot be", () => {
    expect(of({ e_nor: 0 })).toContain("e_nor:wrong");
    expect(of({ g: NaN })).toContain("g:wrong");
    expect(of({ r_shear: -70 })).toEqual(["r_shear:wrong"]);
    // sqrt(140000 / 10000) = 3.74
    expect(of({ nue12: 3.8 })).toEqual(["nue12:wrong"]);
    expect(of({ nue12: 3.7 })).toEqual([]);
    expect(matrixChecks({ ...defaultMatrix("m", "M"), nue: 0.5 }).map((c) => c.field)).toEqual(["nue"]);
  });

  it("marks what is missing", () => {
    expect(of({ r_nor_com: 0, rho: 0 })).toEqual(["rho:missing", "r_nor_com:missing"]);
    expect(of({ r_par_ten: NaN })).toEqual(["r_par_ten:missing"]);
  });

  it("marks what looks like the wrong unit or place", () => {
    expect(of({ e_par: 140 })).toEqual(expect.arrayContaining(["e_nor:unusual", "r_par_ten:unusual"]));
    expect(of({ r_par_ten: 2 })).toEqual(["r_par_ten:unusual"]);
    expect(of({ rho: 1.6 })).toEqual(["rho:unusual"]);
    expect(of({ alpha_t_nor: 28 })).toEqual(["alpha_t_nor:unusual"]);
  });
});
