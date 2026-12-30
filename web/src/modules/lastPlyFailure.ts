import { LastPlyFailureModuleContent } from "../components/LastPlyFailureModuleContent";
import { LastPlyFailureSummary } from "../components/LastPlyFailureSummary";
import type { LaminateModule } from "./types";

export const lastPlyFailure: LaminateModule = {
  scope: "laminate",
  Content: LastPlyFailureModuleContent,
  Summary: LastPlyFailureSummary,
  raw: { entry: "compute_last_ply_failure" },
};
