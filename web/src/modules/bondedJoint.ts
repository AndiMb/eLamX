import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const bondedJoint: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/details/BondedJointContent").then((m) => m.BondedJointContent)),
  Summary: lazyPage(() => import("../components/details/BondedJointSummary").then((m) => m.BondedJointSummary), true),
  raw: { entry: "compute_bonded_joint" },
};
