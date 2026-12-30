import { ExportModuleContent } from "../components/ExportModuleContent";
import type { LaminateModule } from "./types";

export const exportModule: LaminateModule = {
  scope: "laminate",
  Content: ExportModuleContent,
};
