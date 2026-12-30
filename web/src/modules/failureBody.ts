import { lazyPage } from "../lib/lazyPage";
import { failureBodyKey, shownCriteriaFamily } from "../store/failureBodyAtoms";
import type { MaterialModule } from "./types";

export const failureBody: MaterialModule = {
  scope: "material",
  Content: lazyPage(() => import("../components/FailureBodyModuleContent").then((m) => m.FailureBodyModuleContent)),
  raw: {
    entry: "compute_failure_envelope",
    // Of several bodies the one ticked last.
    slot: (get, materialId) => failureBodyKey(materialId, get(shownCriteriaFamily(materialId)).at(-1) ?? ""),
  },
};
