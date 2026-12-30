import { lazyPage } from "../lib/lazyPage";
import type { MaterialModule } from "./types";

export const carpetPlot: MaterialModule = {
  scope: "material",
  Content: lazyPage(() => import("../components/CarpetPlotModuleContent").then((m) => m.CarpetPlotModuleContent)),
  raw: { entry: "compute_carpet_plot" },
};
