import { LaminateFailureModuleContent } from "../components/LaminateFailureModuleContent";
import { envelopeChoiceFamily, laminateEnvelopeKey } from "../store/laminateEnvelopeAtoms";
import type { LaminateModule } from "./types";

export const laminateFailure: LaminateModule = {
  scope: "laminate",
  Content: LaminateFailureModuleContent,
  raw: {
    entry: "compute_laminate_envelope",
    slot: (get, laminateId) => {
      const { kind, resolution } = get(envelopeChoiceFamily(laminateId));
      return laminateEnvelopeKey(laminateId, kind, resolution);
    },
  },
};
