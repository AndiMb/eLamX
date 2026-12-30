import { SpringInModuleContent } from "../components/SpringInModuleContent";
import { SpringInSummary } from "../components/SpringInSummary";
import type { LaminateModule } from "./types";

export const springIn: LaminateModule = {
  scope: "laminate",
  Content: SpringInModuleContent,
  Summary: SpringInSummary,
  raw: { entry: "compute_spring_in" },
};
