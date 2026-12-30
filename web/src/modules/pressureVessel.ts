import { PressureVesselModuleContent } from "../components/PressureVesselModuleContent";
import type { LaminateModule } from "./types";

export const pressureVessel: LaminateModule = {
  scope: "laminate",
  Content: PressureVesselModuleContent,
  raw: { entry: "compute_pressure_vessel" },
};
