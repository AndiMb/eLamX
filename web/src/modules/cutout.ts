import { CutoutModuleContent } from "../components/CutoutModuleContent";
import type { LaminateModule } from "./types";

export const cutout: LaminateModule = {
  scope: "laminate",
  Content: CutoutModuleContent,
  raw: { entry: "compute_cutout" },
};
