import { describe, expect, it } from "vitest";
import { appendPlies, applyLayup, dropLastPly, sharedPlyProperties, type NewPlies } from "./layupEdit";
import { parseLayup } from "./angleStack";
import { defaultLaminateConfig, type LaminateConfig } from "../store/laminateAtoms";

let n = 0;
const options: NewPlies = { newId: () => `new-${n++}`, plyName: (i) => `Lage ${i + 1}`, materialId: "cfk" };

const base = (): LaminateConfig => ({
  ...defaultLaminateConfig("lam", "L", ""),
  layers: [
    { id: "a", name: "Deckschicht", angle: 0, thickness: 0.2, materialId: "cfk", criterionId: "puck" },
    { id: "b", name: "Lage 2", angle: 90, thickness: 0.3, materialId: "gfk", criterionId: "max_stress", extraCriteria: ["puck"] },
  ],
});

const layup = (text: string) => {
  const parsed = parseLayup(text);
  if (!parsed.ok) throw new Error(text);
  return parsed.layup;
};

describe("applyLayup", () => {
  it("keeps a ply that stays in place, all but its angle", () => {
    const next = applyLayup(base(), layup("[30/90]"), options);
    expect(next.layers[0]).toEqual({ ...base().layers[0], angle: 30 });
    expect(next.layers[1]).toEqual(base().layers[1]);
  });

  it("makes new plies like the last one", () => {
    const next = applyLayup(base(), layup("[0/±45/90]s"), options);
    expect(next.layers.map((l) => l.angle)).toEqual([0, 45, -45, 90]);
    expect(next.symmetric).toBe(true);
    expect(next.layers[3]).toMatchObject({ thickness: 0.3, materialId: "gfk", criterionId: "max_stress", extraCriteria: ["puck"] });
    expect(new Set(next.layers.map((l) => l.id)).size).toBe(4);
  });

  it("drops plies a shorter stack no longer has, and the symmetry with the s", () => {
    const next = applyLayup({ ...base(), symmetric: true, withMiddleLayer: true }, layup("[45]"), options);
    expect(next.layers).toHaveLength(1);
    expect(next.symmetric).toBe(false);
    expect(next.withMiddleLayer).toBe(false);
  });
});

describe("one key per ply", () => {
  it("fills an empty laminate from the project's material", () => {
    const next = appendPlies({ ...base(), layers: [] }, [45, -45], options);
    expect(next.layers.map((l) => [l.angle, l.materialId, l.name])).toEqual([
      [45, "cfk", "Lage 1"],
      [-45, "cfk", "Lage 2"],
    ]);
  });

  it("takes the last ply back", () => {
    expect(dropLastPly(base()).layers.map((l) => l.id)).toEqual(["a"]);
    expect(dropLastPly({ ...base(), layers: [] }).layers).toEqual([]);
  });
});

describe("sharedPlyProperties", () => {
  it("names only what every ply agrees on", () => {
    expect(sharedPlyProperties(base().layers)).toEqual({ materialId: null, thickness: null, criterionId: null });
    const same = base().layers.map((l) => ({ ...l, thickness: 0.25 }));
    expect(sharedPlyProperties(same).thickness).toBe(0.25);
    expect(sharedPlyProperties([]).materialId).toBeNull();
  });
});
