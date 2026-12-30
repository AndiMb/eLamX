import { ExportModuleContent } from "../components/ExportModuleContent";
import { ExportSummary } from "../components/ExportSummary";
import type { LaminateModule } from "./types";

export const exportModule: LaminateModule = {
  scope: "laminate",
  Content: ExportModuleContent,
  Summary: ExportSummary,
};
