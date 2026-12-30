import { lazyPage } from "../lib/lazyPage";
import type { LaminateModule } from "./types";

export const boltedJoint: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/details/BoltedJointContent").then((m) => m.BoltedJointContent)),
  Summary: lazyPage(() => import("../components/details/BoltedJointSummary").then((m) => m.BoltedJointSummary), true),
  raw: { entry: "compute_bolted_joint" },
};
