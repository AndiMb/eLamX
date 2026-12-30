import { lazyPage } from "../lib/lazyPage";
import { PressureVesselSummary } from "../components/PressureVesselSummary";
import { isTube } from "../lib/isTube";
import { pressureVesselInputFamily } from "../store/pressureVesselAtoms";
import type { LaminateModule } from "./types";

export const pressureVessel: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/PressureVesselModuleContent").then((m) => m.PressureVesselModuleContent)),
  Summary: PressureVesselSummary,
  raw: {
    entry: "compute_pressure_vessel",
    also: [{ entry: "compute_tube", label: "rawData.tube", active: (get, id) => isTube(get(pressureVesselInputFamily(id))), instead: true }],
  },
};
