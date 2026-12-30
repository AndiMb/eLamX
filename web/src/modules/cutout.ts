import { CutoutModuleContent } from "../components/CutoutModuleContent";
import { CutoutSummary } from "../components/CutoutSummary";
import type { LaminateModule } from "./types";

export const cutout: LaminateModule = {
  scope: "laminate",
  Content: CutoutModuleContent,
  Summary: CutoutSummary,
  raw: { entry: "compute_cutout" },
};
