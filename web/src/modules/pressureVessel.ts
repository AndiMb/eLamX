import { lazyPage } from "../lib/lazyPage";
import { PressureVesselSummary } from "../components/PressureVesselSummary";
import type { LaminateModule } from "./types";

export const pressureVessel: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/PressureVesselModuleContent").then((m) => m.PressureVesselModuleContent)),
  Summary: PressureVesselSummary,
  raw: { entry: "compute_pressure_vessel" },
};
