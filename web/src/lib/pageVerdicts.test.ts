import { describe, expect, it } from "vitest";
import { cutoutExtremes, peakOf } from "./cutoutExtremes";
import { deflectionVerdict } from "./deflectionVerdict";
import { lpfVerdict, parseLastPlyFailure } from "./lpfVerdict";
import { rayVerdict } from "./rayVerdict";
import { defaultMaterial } from "./constants";
import { emptyLoads, type CutoutPointDto, type DeformationInputDto } from "./types";
import type { LaminateEnvelopeRay } from "./generated/LaminateEnvelopeRay";
import type { RayCase } from "../store/laminateEnvelopeAtoms";

describe("deflectionVerdict", () => {
  const input = (patch: Partial<DeformationInputDto> = {}) =>
    ({
      length: 500, width: 500, bc_x: 0, bc_y: 0, m: 10, n: 10, stiffeners: [],
      loads: [{ kind: "Surface", name: "q", force: 1 }], max_displacement_z: 5, ...patch,
    }) as unknown as DeformationInputDto;
  const result = (max: number | null, min: number | null = 0, symmetryWarning = false) => ({
    maxDeflection: max, minDeflection: min, symmetryWarning,
  });

  it("holds only below a limit that is set", () => {
    expect(deflectionVerdict(input(), result(3)).state).toBe("holds");
    expect(deflectionVerdict(input({ max_displacement_z: 0 }), result(3)).state).toBe("value");
  });
  it("counts an upward deflection as well", () => {
    expect(deflectionVerdict(input(), result(0, -6))).toMatchObject({ state: "fails", magnitude: 6 });
  });
  it("says nothing without a load or without a number", () => {
    expect(deflectionVerdict(input({ loads: [] }), result(0)).state).toBe("unloaded");
    expect(deflectionVerdict(input(), result(null)).state).toBe("unknown");
    expect(deflectionVerdict(input(), result(3, NaN)).state).toBe("unknown");
  });
  it("does not vouch for a number the theory does not cover", () => {
    expect(deflectionVerdict(input({ max_displacement_z: 100 }), result(60))).toMatchObject({ state: "uncertain", doubts: ["large"] });
    expect(deflectionVerdict(input(), result(3, 0, true))).toMatchObject({ state: "uncertain", doubts: ["symmetry"] });
  });
});

describe("lpfVerdict", () => {
  const rr = (value: number | null) => ({ minimal_reserve_factor: value, failure_name: "x", failure_type: "MatrixFailure" });
  const json = (first: number | null, last: number | null, ply: number | null = first, type = "MatrixFailure") =>
    JSON.stringify({
      iterations: [
        {
          layer_number: 2, reserve_factor: first, failure_type: type, failure_name: "MatrixFailureTension",
          layer_results: [{ layer_number: 2, rr_lower: rr(ply), rr_upper: rr(ply), by_criterion: [], governing_lower: "max_stress", governing_upper: "max_stress" }],
        },
      ],
      first_fibre_failure: null, first_matrix_failure: null, first_epsilon: null,
      exceedance_factor: { reserve_factor: last, iteration: 0 },
    });
  const materials = { m: { ...defaultMaterial(), id: "m", r_par_ten: 1, r_par_com: 1, r_nor_ten: 1, r_nor_com: 1, r_shear: 1 } };
  const loads = { ...emptyLoads(), n_x: 1 };
  const verdict = (text: string, l = loads, m: Parameters<typeof lpfVerdict>[3] = materials, keep = false) =>
    lpfVerdict(parseLastPlyFailure(text), { loads: l, keep_hygrothermal_constant: keep }, [{ material_id: "m" }], m);

  it("counts temperature as a load unless it is held constant", () => {
    const cooled = { ...emptyLoads(), delta_t: -100 };
    expect(verdict(json(1.2, 2), cooled).state).toBe("holds");
    expect(verdict(json(1.2, 2), cooled, materials, true).state).toBe("unloaded");
  });

  it("asks for the limits of the material's own, which the analysis computes with", () => {
    const strain = json(1.2, 2).replaceAll("max_stress", "max_strain");
    const without = { m: { ...materials.m, additional_values: { ...materials.m.additional_values, "max_strain.eps_x": 0 } } };
    expect(verdict(strain).state).toBe("holds");
    expect(verdict(strain, loads, without).state).toBe("missingStrengths");
  });

  it("tells first-ply failure from the failure of the laminate", () => {
    expect(verdict(json(1.2, 2)).state).toBe("holds");
    expect(verdict(json(0.8, 2)).state).toBe("firstPly");
    expect(verdict(json(0.3, 0.9)).state).toBe("fails");
  });
  it("is not talked out of a failed ply by a j_A above one", () => {
    expect(verdict(json(1.1, 2, 0.9))).toMatchObject({ state: "firstPly", first: 0.9 });
  });
  it("says nothing without load, strengths or numbers", () => {
    expect(verdict(json(1.2, 2), emptyLoads()).state).toBe("unloaded");
    expect(verdict(json(null, null, null, "Undamaged")).state).not.toBe("holds");
    expect(verdict(json(1.2, 2), loads, { m: { ...materials.m, r_shear: 0 } })).toEqual({ state: "missingStrengths", materialIds: ["m"] });
    expect(verdict(json(null, 2)).state).toBe("notANumber");
  });
});

describe("rayVerdict", () => {
  const ray = (rf: number | null, layer: number | null = 0) => ({ rf, layer }) as unknown as LaminateEnvelopeRay;
  const loaded = (hygrothermal = false) => ({ kind: "ray", hygrothermal }) as unknown as RayCase;

  it("places the load inside or outside", () => {
    expect(rayVerdict({ ray: ray(1.5), rayCase: loaded() }, [])).toEqual({ state: "inside", rf: 1.5, layer: 1 });
    expect(rayVerdict({ ray: ray(0.5), rayCase: loaded() }, []).state).toBe("outside");
  });
  it("speaks of the mechanical part alone under temperature or moisture", () => {
    expect(rayVerdict({ ray: ray(1.5), rayCase: loaded(true) }, []).state).toBe("mechanicalInside");
  });
  it("gives no verdict without strengths, number or point", () => {
    expect(rayVerdict({ ray: ray(1.5), rayCase: loaded() }, ["m"]).state).toBe("missingStrengths");
    expect(rayVerdict({ ray: ray(null), rayCase: loaded() }, []).state).toBe("noNumber");
    expect(rayVerdict({ ray: ray(0, null), rayCase: loaded() }, []).state).toBe("noNumber");
    expect(rayVerdict({ ray: null, rayCase: { kind: "unsupported" } as RayCase }, []).state).toBe("noPoint");
  });
});

describe("cutoutExtremes", () => {
  const points = (values: (number | null)[]) => values.map((n_x, i) => ({ alpha: i * 10, n_x }) as CutoutPointDto);
  it("finds both extremes and the larger in magnitude", () => {
    const extremes = cutoutExtremes(points([1, -5, 3]), "n_x")!;
    expect(extremes).toEqual({ min: { value: -5, alpha: 10 }, max: { value: 3, alpha: 20 } });
    expect(peakOf(extremes).value).toBe(-5);
  });
  it("has none where a point has no number", () => {
    expect(cutoutExtremes(points([1, null]), "n_x")).toBeNull();
    expect(cutoutExtremes([], "n_x")).toBeNull();
  });
});
