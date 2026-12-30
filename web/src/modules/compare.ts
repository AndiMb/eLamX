import { lazyPage } from "../lib/lazyPage";
import type { ProjectModule } from "./types";

export const compare: ProjectModule = {
  scope: "project",
  Content: lazyPage(() => import("../routes/ComparePage").then((m) => m.ComparePage)),
};
