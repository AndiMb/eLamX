import { PressureVesselModuleContent } from "../components/PressureVesselModuleContent";
import { PressureVesselSummary } from "../components/PressureVesselSummary";
import type { LaminateModule } from "./types";

export const pressureVessel: LaminateModule = {
  scope: "laminate",
  Content: PressureVesselModuleContent,
  Summary: PressureVesselSummary,
  raw: { entry: "compute_pressure_vessel" },
};
