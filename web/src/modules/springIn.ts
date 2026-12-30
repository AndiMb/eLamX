import { lazyPage } from "../lib/lazyPage";
import { SpringInSummary } from "../components/SpringInSummary";
import type { LaminateModule } from "./types";

export const springIn: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/SpringInModuleContent").then((m) => m.SpringInModuleContent)),
  Summary: SpringInSummary,
  raw: { entry: "compute_spring_in" },
};
