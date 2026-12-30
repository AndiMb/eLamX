import { lazyPage } from "../lib/lazyPage";
import { DeformationSummary } from "../components/DeformationSummary";
import type { LaminateModule } from "./types";

export const deformation: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/DeformationModuleContent").then((m) => m.DeformationModuleContent)),
  Summary: DeformationSummary,
  raw: { entry: "compute_deformation" },
};
