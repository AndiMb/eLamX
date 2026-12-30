import { CltModuleContent } from "../components/CltModuleContent";
import { StrengthSummary } from "../components/StrengthSummary";
import { activeLoadCaseFamily } from "../store/laminateAtoms";
import type { LaminateModule } from "./types";

export const clt: LaminateModule = {
  scope: "laminate",
  Content: CltModuleContent,
  Summary: StrengthSummary,
  raw: {
    entry: "compute_clt",
    also: [{ entry: "compute_interlaminar_shear", label: "rawData.shear", active: (get, id) => get(activeLoadCaseFamily(id)).transverse !== undefined }],
  },
};
