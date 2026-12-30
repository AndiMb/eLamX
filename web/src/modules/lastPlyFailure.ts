import { LastPlyFailureModuleContent } from "../components/LastPlyFailureModuleContent";
import type { LaminateModule } from "./types";

export const lastPlyFailure: LaminateModule = {
  scope: "laminate",
  Content: LastPlyFailureModuleContent,
  raw: { entry: "compute_last_ply_failure" },
};
