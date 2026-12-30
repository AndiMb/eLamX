import { lazyPage } from "../lib/lazyPage";
import type { ProjectModule } from "./types";

export const sandwich: ProjectModule = {
  scope: "project",
  Content: lazyPage(() => import("../components/sandwich/SandwichContent").then((m) => m.SandwichContent)),
};
