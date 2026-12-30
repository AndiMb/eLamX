import { BucklingModuleContent } from "../components/BucklingModuleContent";
import { BucklingSummary } from "../components/BucklingSummary";
import type { LaminateModule } from "./types";

export const buckling: LaminateModule = {
  scope: "laminate",
  Content: BucklingModuleContent,
  Summary: BucklingSummary,
  raw: { entry: "compute_buckling" },
};
