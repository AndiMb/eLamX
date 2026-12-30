// What the load point says about the open load case.
import type { LaminateEnvelopeRay } from "./generated/LaminateEnvelopeRay";
import type { RayCase } from "../store/laminateEnvelopeAtoms";

export type RayVerdict =
  | { state: "noPoint" }
  | { state: "noNumber" }
  | { state: "missingStrengths"; materialIds: readonly string[] }
  | {
      /** `mechanical…`: the load case has a temperature or moisture change
       *  too, which the surface knows nothing of - so it is no verdict. */
      state: "inside" | "outside" | "mechanicalInside" | "mechanicalOutside";
      rf: number;
      layer: number;
    };

export function rayVerdict(
  data: { ray: LaminateEnvelopeRay | null; rayCase: RayCase },
  missing: readonly string[],
): RayVerdict {
  const { ray, rayCase } = data;
  if (rayCase.kind === "unsupported") return { state: "noPoint" };
  if (missing.length > 0) return { state: "missingStrengths", materialIds: missing };
  // JSON has no NaN: a factor without a number arrives as null. Without a
  // governing ply the factor is the zero the search started from.
  if (!ray || ray.layer === null || typeof ray.rf !== "number" || !Number.isFinite(ray.rf)) return { state: "noNumber" };
  const inside = ray.rf >= 1;
  const state = rayCase.hygrothermal ? (inside ? "mechanicalInside" : "mechanicalOutside") : inside ? "inside" : "outside";
  return { state, rf: ray.rf, layer: ray.layer + 1 };
}
