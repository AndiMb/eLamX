import { SpringInModuleContent } from "../components/SpringInModuleContent";
import type { LaminateModule } from "./types";

export const springIn: LaminateModule = {
  scope: "laminate",
  Content: SpringInModuleContent,
  raw: { entry: "compute_spring_in" },
};
