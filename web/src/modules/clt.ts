import { CltModuleContent } from "../components/CltModuleContent";
import { StrengthSummary } from "../components/StrengthSummary";
import type { LaminateModule } from "./types";

// Its raw data have the middles of the plies and the shear between them too.
export const clt: LaminateModule = {
  scope: "laminate",
  Content: CltModuleContent,
  Summary: StrengthSummary,
  raw: { entry: "compute_clt" },
};
