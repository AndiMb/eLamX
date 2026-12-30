import { lazyPage } from "../lib/lazyPage";
import type { ProjectModule } from "./types";

export const draping: ProjectModule = {
  scope: "project",
  Content: lazyPage(() => import("../components/draping/DrapingContent").then((m) => m.DrapingContent)),
};
