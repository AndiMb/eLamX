import { CarpetPlotModuleContent } from "../components/CarpetPlotModuleContent";
import type { MaterialModule } from "./types";

export const carpetPlot: MaterialModule = {
  scope: "material",
  Content: CarpetPlotModuleContent,
  raw: { entry: "compute_carpet_plot" },
};
