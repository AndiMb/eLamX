import { ComparePage } from "../routes/ComparePage";
import type { ProjectModule } from "./types";

export const compare: ProjectModule = {
  scope: "project",
  Content: ComparePage,
};
