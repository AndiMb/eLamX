import { describe, expect, it } from "vitest";
import { parseCoreResult } from "./coreResults";
import type { CltResponse } from "./types";

const surface = (value: number | null, note?: string) => ({ failure_name: "", minimal_reserve_factor: value, failure_type: "undamaged", note });

describe("parseCoreResult", () => {
  it("tells an unloaded ply from one without an answer", () => {
    const json = JSON.stringify({
      layer_results: [{ rr_lower: surface(null), rr_upper: surface(null, "undefined"), by_criterion: [{ rr_lower: surface(null), rr_upper: surface(2) }] }],
    });
    const [layer] = parseCoreResult<CltResponse>(json).layer_results;
    expect(layer.rr_lower.minimal_reserve_factor).toBe(Infinity);
    expect(layer.rr_upper.minimal_reserve_factor).toBeNull();
    expect(layer.by_criterion[0].rr_lower.minimal_reserve_factor).toBe(Infinity);
  });
});
