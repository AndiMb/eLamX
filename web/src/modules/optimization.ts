import { OptimizationModuleContent } from "../components/OptimizationModuleContent";
import type { ProjectModule } from "./types";

export const optimization: ProjectModule = {
  scope: "project",
  Content: OptimizationModuleContent,
  raw: { entry: "optimize" },
};
