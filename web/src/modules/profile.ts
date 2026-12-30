import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const profile: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/details/ProfileContent").then((m) => m.ProfileContent)),
  Summary: lazyPage(() => import("../components/details/ProfileSummary").then((m) => m.ProfileSummary), true),
  raw: { entry: "compute_profile" },
};
