import { lazyPage } from "../lib/lazyPage";
import { CutoutSummary } from "../components/CutoutSummary";
import { cutoutInputFamily } from "../store/cutoutAtoms";
import type { LaminateModule } from "./types";

export const cutout: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/CutoutModuleContent").then((m) => m.CutoutModuleContent)),
  Summary: CutoutSummary,
  raw: {
    entry: "compute_cutout",
    also: [{ entry: "compute_notch", label: "rawData.notch", active: (get, id) => get(cutoutInputFamily(id)).notch !== undefined, first: true }],
  },
};
