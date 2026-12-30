import { lazyPage } from "../lib/lazyPage";
import type { ProjectModule } from "./types";

export const optimization: ProjectModule = {
  scope: "project",
  Content: lazyPage(() => import("../components/OptimizationModuleContent").then((m) => m.OptimizationModuleContent)),
  raw: { entry: "optimize" },
};
