import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const lastPlyFailure: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/LastPlyFailureModuleContent").then((m) => m.LastPlyFailureModuleContent)),
  raw: { entry: "compute_last_ply_failure" },
};
