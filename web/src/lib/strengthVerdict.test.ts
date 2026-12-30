import { describe, expect, it } from "vitest";
import { failedPlies, hasStrengthsFor, reserveOf, strengthVerdict } from "./strengthVerdict";
import { parseReserves } from "./reserve";
import { defaultMaterial } from "./constants";
import { CRITERIA, type CltResponse, type LayerResultDto, type MaterialDto } from "./types";
import { elamx } from "./wasm";
import { buildCltRequest, laminateDtoOf } from "../store/derivedAtoms";
import { defaultLaminateConfig } from "../store/laminateAtoms";

const material: MaterialDto = { ...defaultMaterial(), id: "m" };
const reserve = (value: number, name = "FiberFailure") => ({
  minimal_reserve_factor: value,
  failure_name: name,
  failure_type: "FiberFailure" as const,
});
function ply(nr: number, lower: number, upper = lower, extra: Partial<LayerResultDto> = {}): LayerResultDto {
  return {
    layer_number: nr,
    rr_lower: reserve(lower),
    rr_upper: reserve(upper),
    governing_lower: "puck",
    governing_upper: "puck",
    by_criterion: [],
    ...extra,
  } as unknown as LayerResultDto;
}
const of = (layers: LayerResultDto[], materials: MaterialDto[] = [material], ids = layers.map(() => "m")) =>
  strengthVerdict({ layer_results: layers, layer_contributions: ids.map((material_id) => ({ material_id })) }, Object.fromEntries(materials.map((m) => [m.id, m])));

describe("what is said about strength", () => {
  it("names the governing ply, and changes over at exactly 1", () => {
    expect(of([ply(1, 3), ply(2, 2, 1)])).toMatchObject({ state: "holds", layerNumber: 2 });
    expect(of([ply(1, 3), ply(2, 2, 0.9996)])).toMatchObject({ state: "fails", layerNumber: 2 });
  });

  it("names the middle of a ply where that is worse than its surfaces", () => {
    const middle = (value: number) => ({ middle: { rr: reserve(value), governing: "puck" } }) as unknown as Partial<LayerResultDto>;
    expect(of([ply(1, 3, 3, middle(1.5)), ply(2, 2, 2, middle(2.5))])).toMatchObject({ state: "holds", layerNumber: 1, place: "middle" });
    expect(of([ply(1, 3, 3, middle(0.9)), ply(2, 2, 2, middle(2))])).toMatchObject({ state: "fails", layerNumber: 1, place: "middle" });
    expect(of([ply(1, 3, 3, middle(4)), ply(2, 2, 2, middle(2))])).toMatchObject({ place: "upper" });
    expect(of([ply(1, 3, 3, middle(NaN))]).state).not.toBe("holds");
  });

  it("is never positive without strengths", () => {
    const bare = { ...material, r_shear: 0 };
    expect(of([ply(1, 5)], [bare])).toEqual({ state: "missingStrengths", materialIds: ["m"] });
    expect(of([ply(1, 5)], [{ ...material, r_par_ten: NaN }]).state).toBe("missingStrengths");
    expect(of([ply(1, 5)], []).state).toBe("missingStrengths");
    // A reserve of 0 from a strength of 0 is no failure either.
    expect(of([ply(1, 0)], [bare]).state).toBe("missingStrengths");
  });

  it("is never positive where a criterion has no number", () => {
    expect(of([ply(1, 2), ply(2, NaN, 3)])).toEqual({ state: "notANumber", layerNumbers: [2] });
    // Also when a further criterion has none, which the ply's own value hides.
    const hidden = ply(1, 2, 2, { by_criterion: [{ id: "puck", rr_lower: reserve(2), rr_upper: reserve(2) }, { id: "tsai_wu", rr_lower: reserve(NaN), rr_upper: reserve(3) }] });
    expect(of([hidden]).state).toBe("notANumber");
  });

  it("says a certain failure in spite of a gap elsewhere", () => {
    const bare = { ...material, id: "bare", r_shear: 0 };
    expect(of([ply(1, 0), ply(2, 0.5)], [material, bare], ["bare", "m"])).toMatchObject({ state: "fails", layerNumber: 2 });
    expect(of([ply(1, NaN), ply(2, 0.5)])).toMatchObject({ state: "fails", layerNumber: 2 });
  });

  it("does not call an unloaded laminate strong", () => {
    expect(of([ply(1, Infinity), ply(2, Infinity)])).toEqual({ state: "unloaded" });
    expect(of([])).toEqual({ state: "noPlies" });
  });

  it("asks for the values the criterion uses", () => {
    expect(hasStrengthsFor({ ...material, r_shear: 0 }, "fibre_failure")).toBe(true);
    expect(hasStrengthsFor({ ...material, r_par_com: 0 }, "fibre_failure")).toBe(false);
  });
});

describe("the shear between the plies", () => {
  const known = (reserve_factor: number | null, strength_missing = false) => ({ reserve_factor, strength_missing });
  const sheared = (layers: LayerResultDto[], plies: object[], extra: object = {}) =>
    strengthVerdict(
      { layer_results: layers, layer_contributions: layers.map(() => ({ material_id: "m" })), interlaminar: { plies: plies.map((p, i) => ({ layer_number: i + 1, ...p })) } as never, ...extra },
      { m: material },
    );

  it("governs where it is worse than every ply, and only there", () => {
    expect(sheared([ply(1, 3), ply(2, 2)], [known(1.5), known(1.5)])).toEqual({ state: "holds", reserve: 1.5, layerNumber: 1, place: "shear", mode: "", criterion: "" });
    expect(sheared([ply(1, 3), ply(2, 2)], [known(0.9), known(0.8)])).toMatchObject({ state: "fails", reserve: 0.8, layerNumber: 2, place: "shear" });
    expect(sheared([ply(1, 3), ply(2, 2)], [known(2), known(4)])).toMatchObject({ state: "holds", reserve: 2, layerNumber: 2, place: "upper" });
  });

  it("is a load of its own", () => {
    expect(sheared([ply(1, Infinity)], [known(1.5)])).toMatchObject({ state: "holds", place: "shear" });
    expect(sheared([ply(1, Infinity)], [known(null)])).toEqual({ state: "unloaded" });
  });

  it("is never positive where it is not known", () => {
    expect(sheared([ply(1, 3)], [known(null, true)])).toEqual({ state: "missingStrengths", materialIds: ["m"], shear: true });
    expect(sheared([ply(1, 0.5)], [known(null, true)])).toMatchObject({ state: "fails", reserve: 0.5 });
    expect(reserveOf(sheared([ply(1, 3)], [], { interlaminar: undefined, interlaminar_error: { code: "stiffness" } }))).toBeNull();
  });

  it("counts among the plies that fail", () => {
    const layers = [ply(1, 3), ply(2, 0.5, 0.5, { failed: true })];
    expect(failedPlies({ layer_results: layers })).toBe(1);
    expect(failedPlies({ layer_results: layers, interlaminar: { plies: [known(0.9), known(0.9)] } as never })).toBe(2);
  });
});

describe("with the core's own answers", () => {
  const verdictOf = async (m: MaterialDto, criterion: string, load: number) => {
    const config = defaultLaminateConfig("l", "L", m.id);
    config.layers = config.layers.map((l) => ({ ...l, criterionId: criterion as (typeof CRITERIA)[number]["id"] }));
    const loadCase = { ...config.loadCases[0], dofValues: [load, 0, 0, 0, 0, 0] };
    const json = await elamx.compute_clt(JSON.stringify(buildCltRequest(laminateDtoOf(config), { [m.id]: m }, loadCase)));
    const clt = parseReserves<CltResponse>(json);
    return strengthVerdict(clt, { [m.id]: m });
  };
  const zero: MaterialDto = { ...material, r_par_ten: 0, r_par_com: 0, r_nor_ten: 0, r_nor_com: 0, r_shear: 0 };

  it.each(CRITERIA.map((c) => c.id))("%s without strengths is not a pass", async (criterion) => {
    const limits = criterion === "max_strain" ? { additional_values: { ...material.additional_values, "max_strain.eps_x": 0, "max_strain.eps_y": 0, "max_strain.gamma_xy": 0 } } : {};
    expect((await verdictOf({ ...zero, ...limits }, criterion, 100)).state).toBe("missingStrengths");
  });

  it("tells holding, failing and unloaded apart", async () => {
    expect((await verdictOf(material, "puck", 1)).state).toBe("holds");
    expect((await verdictOf(material, "puck", 1e6)).state).toBe("fails");
    expect((await verdictOf(material, "puck", 0)).state).toBe("unloaded");
  });
});
