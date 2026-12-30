import { DeformationModuleContent } from "../components/DeformationModuleContent";
import { DeformationSummary } from "../components/DeformationSummary";
import type { LaminateModule } from "./types";

export const deformation: LaminateModule = {
  scope: "laminate",
  Content: DeformationModuleContent,
  Summary: DeformationSummary,
  raw: { entry: "compute_deformation" },
};
