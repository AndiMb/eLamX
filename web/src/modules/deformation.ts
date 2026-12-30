import { DeformationModuleContent } from "../components/DeformationModuleContent";
import type { LaminateModule } from "./types";

export const deformation: LaminateModule = {
  scope: "laminate",
  Content: DeformationModuleContent,
  raw: { entry: "compute_deformation" },
};
