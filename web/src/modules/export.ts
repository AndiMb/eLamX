import { lazyPage } from "../lib/lazyPage";
import { ExportSummary } from "../components/ExportSummary";
import type { LaminateModule } from "./types";

export const exportModule: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/ExportModuleContent").then((m) => m.ExportModuleContent)),
  Summary: ExportSummary,
};
