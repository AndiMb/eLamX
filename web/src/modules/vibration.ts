import { lazyPage } from "../lib/lazyPage";
import { VibrationSummary } from "../components/VibrationSummary";
import type { LaminateModule } from "./types";

export const vibration: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/VibrationModuleContent").then((m) => m.VibrationModuleContent)),
  Summary: VibrationSummary,
  raw: { entry: "compute_vibration" },
};
