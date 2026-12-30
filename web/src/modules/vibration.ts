import { VibrationModuleContent } from "../components/VibrationModuleContent";
import type { LaminateModule } from "./types";

export const vibration: LaminateModule = {
  scope: "laminate",
  Content: VibrationModuleContent,
  raw: { entry: "compute_vibration" },
};
