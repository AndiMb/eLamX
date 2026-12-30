import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const vibration: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/VibrationModuleContent").then((m) => m.VibrationModuleContent)),
  raw: { entry: "compute_vibration" },
};
