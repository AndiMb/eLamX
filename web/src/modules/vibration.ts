import { VibrationModuleContent } from "../components/VibrationModuleContent";
import { VibrationSummary } from "../components/VibrationSummary";
import type { LaminateModule } from "./types";

export const vibration: LaminateModule = {
  scope: "laminate",
  Content: VibrationModuleContent,
  Summary: VibrationSummary,
  raw: { entry: "compute_vibration" },
};
