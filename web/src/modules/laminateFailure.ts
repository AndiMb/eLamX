import { lazyPage } from "../lib/lazyPage";
import { LaminateFailureSummary } from "../components/LaminateFailureSummary";
import { envelopeChoiceFamily, laminateEnvelopeKey } from "../store/laminateEnvelopeAtoms";
import type { LaminateModule } from "./types";

export const laminateFailure: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/LaminateFailureModuleContent").then((m) => m.LaminateFailureModuleContent)),
  Summary: LaminateFailureSummary,
  raw: {
    entry: "compute_laminate_envelope",
    slot: (get, laminateId) => {
      const { kind, resolution } = get(envelopeChoiceFamily(laminateId));
      return laminateEnvelopeKey(laminateId, kind, resolution);
    },
  },
};
