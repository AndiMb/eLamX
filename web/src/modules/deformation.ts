import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const deformation: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/DeformationModuleContent").then((m) => m.DeformationModuleContent)),
  raw: { entry: "compute_deformation" },
};
