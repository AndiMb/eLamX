import { lazyPage } from "../lib/lazyPage";
import { BucklingSummary } from "../components/BucklingSummary";
import type { LaminateModule } from "./types";

export const buckling: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/BucklingModuleContent").then((m) => m.BucklingModuleContent)),
  Summary: BucklingSummary,
  raw: { entry: "compute_buckling" },
};
