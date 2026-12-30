import { lazyPage } from "../lib/lazyPage";
import type { ProjectModule } from "./types";

export const testEvaluation: ProjectModule = {
  scope: "project",
  Content: lazyPage(() => import("../components/details/TestEvaluationContent").then((m) => m.TestEvaluationContent)),
};
