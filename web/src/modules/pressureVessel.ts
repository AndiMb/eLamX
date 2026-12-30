import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const pressureVessel: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/PressureVesselModuleContent").then((m) => m.PressureVesselModuleContent)),
  raw: { entry: "compute_pressure_vessel" },
};
