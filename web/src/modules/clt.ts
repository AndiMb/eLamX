import { CltModuleContent } from "../components/CltModuleContent";
import { StrengthSummary } from "../components/StrengthSummary";
import type { LaminateModule } from "./types";

export const clt: LaminateModule = {
  scope: "laminate",
  Content: CltModuleContent,
  Summary: StrengthSummary,
  raw: { entry: "compute_clt" },
};
