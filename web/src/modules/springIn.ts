import { lazyPage } from "../lib/lazyPage";
import { SpringInSummary } from "../components/SpringInSummary";
import { springInInputFamily } from "../store/springInAtoms";
import type { LaminateModule } from "./types";

export const springIn: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/SpringInModuleContent").then((m) => m.SpringInModuleContent)),
  Summary: SpringInSummary,
  raw: {
    entry: "compute_spring_in",
    also: [{ entry: "compute_corner_unfolding", label: "rawData.corner", active: (get, id) => Boolean(get(springInInputFamily(id)).opening_moment), first: true }],
  },
};
