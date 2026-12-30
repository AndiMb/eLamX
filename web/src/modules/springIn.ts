import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const springIn: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/SpringInModuleContent").then((m) => m.SpringInModuleContent)),
  raw: { entry: "compute_spring_in" },
};
