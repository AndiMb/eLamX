import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const cutout: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/CutoutModuleContent").then((m) => m.CutoutModuleContent)),
  raw: { entry: "compute_cutout" },
};
