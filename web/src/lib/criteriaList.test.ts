import { describe, expect, it } from "vitest";
import {
  addCriterion,
  criteriaOf,
  moveCriterion,
  removeCriterion,
  checksOf,
  levelsDto,
  withChecks,
  withPrimary,
} from "./criteriaList";
import type { LayerRow } from "./constants";

const list = (...ids: LayerRow["criterionId"][]) => ids.map((id) => ({ id, level: 1 }));
const row: LayerRow = {
  id: "a",
  name: "Lage 1",
  angle: 0,
  thickness: 0.125,
  materialId: "m",
  criterionId: "puck",
};

describe("Kriterienliste einer Lage", () => {
  it("liest das primäre Kriterium zuerst, jedes nur einmal", () => {
    expect(criteriaOf(row)).toEqual(["puck"]);
    expect(criteriaOf({ ...row, extraCriteria: ["hashin", "puck", "tsai_wu"] })).toEqual([
      "puck",
      "hashin",
      "tsai_wu",
    ]);
  });

  it("schreibt die Liste in primär und Zusatz zurück", () => {
    expect(withChecks(row, list("tsai_wu", "hashin"))).toEqual({
      ...row,
      criterionId: "tsai_wu",
      extraCriteria: ["hashin"],
    });
    // One criterion: no extraCriteria key at all, as before the feature.
    const single = withChecks({ ...row, extraCriteria: ["hashin"], criterionLevel: 0.5, extraLevels: [0.6] }, list("hashin"));
    expect(single).toEqual({ ...row, criterionId: "hashin" });
    expect("extraCriteria" in single).toBe(false);
    // A ply always keeps a criterion.
    expect(withChecks(row, [])).toBe(row);
  });

  it("setzt ein neues primäres Kriterium an die erste Stelle", () => {
    const listed = { ...row, extraCriteria: ["hashin", "tsai_wu"] as LayerRow["extraCriteria"] };
    expect(criteriaOf(withPrimary(listed, "tsai_wu"))).toEqual(["tsai_wu", "hashin"]);
    expect(criteriaOf(withPrimary(listed, "max_stress"))).toEqual(["max_stress", "hashin", "tsai_wu"]);
  });

  it("führt je Kriterium sein Lastniveau mit", () => {
    const listed = withChecks(row, [{ id: "puck", level: 1 }, { id: "hashin", level: 0.667 }]);
    expect(levelsDto(listed)).toEqual({ extra_levels: [0.667] });
    expect(checksOf(listed)).toEqual([{ id: "puck", level: 1 }, { id: "hashin", level: 0.667 }]);
    // Moves up with its level; another one starts at full load.
    expect(levelsDto(withPrimary(listed, "hashin"))).toEqual({ criterion_level: 0.667 });
    expect(levelsDto(withPrimary(withPrimary(listed, "hashin"), "puck"))).toEqual({});
    // eLamX can have the same criterion twice at different levels.
    const twice = withChecks(row, [{ id: "puck", level: 1 }, { id: "puck", level: 0.5 }, { id: "puck", level: 1 }]);
    expect(checksOf(twice)).toEqual([{ id: "puck", level: 1 }, { id: "puck", level: 0.5 }]);
    expect(levelsDto(row)).toEqual({});
  });

  it("verschiebt, ergänzt und entfernt", () => {
    expect(moveCriterion(["puck", "hashin", "tsai_wu"], 2, -1)).toEqual(["puck", "tsai_wu", "hashin"]);
    expect(moveCriterion(["puck", "hashin"], 0, -1)).toEqual(["puck", "hashin"]);
    expect(moveCriterion(["puck", "hashin"], 1, 1)).toEqual(["puck", "hashin"]);
    expect(addCriterion(list("puck"), "hashin")).toEqual(list("puck", "hashin"));
    expect(addCriterion(list("puck"), "puck")).toEqual(list("puck"));
    expect(removeCriterion(["puck", "hashin"], 0)).toEqual(["hashin"]);
    expect(removeCriterion(["puck"], 0)).toEqual(["puck"]);
  });
});
