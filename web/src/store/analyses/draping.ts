import type { SavedDrapingInput } from "../../lib/generated/SavedDrapingInput";
import type { SavedDrapingVariant } from "../../lib/generated/SavedDrapingVariant";
import type { ListedKind } from "./types";

/** A variant as eLamX starts it: a fabric laid on the middle of the body. */
export function drapingVariant(body: string, dimensions: number[]): SavedDrapingVariant {
  return {
    body,
    dimensions,
    start_u: 0,
    start_v: 0,
    warp_angle: 0,
    weave_angle: 90,
    spacing: 0,
    fabric: "woven",
    start_line: "geodesic",
  };
}

/** Drapings. eLamX saves nothing for them, so they stand in the part of the
 *  file that is this program's own. */
export const drapingKind: ListedKind<SavedDrapingInput> = {
  id: "draping",
  scope: "project",
  fileKey: "drapings",
  // The two bodies eLamX's window opens with.
  defaultInput: () => ({
    variants: [drapingVariant("hemisphere", [100]), drapingVariant("double_dome", [80, 25, 60, 100, 25, 40])],
    compare: false,
    kept: [],
    locking_angle: 40,
    quantity: "shear",
  }),
};
