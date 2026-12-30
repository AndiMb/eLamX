import type { BoltedJointInput } from "../../lib/generated/BoltedJointInput";
import type { ListedKind } from "./types";

/** Bolted joints of a laminate, `<boltedjoint>` in the file. It starts from
 *  the core's own defaults, which has neither load nor strengths. */
export const boltedJointKind: ListedKind<BoltedJointInput> = {
  id: "boltedJoint",
  scope: "laminate",
  fileKey: "bolted_joints",
  defaultInput: () => ({
    load: null,
    diameter: 6,
    pitch_width: 30,
    edge_distance: 18,
    pitch_length: 24,
    partner: { kind: "same" },
    bolt_e: 110_000,
    allow_bolt_shear: null,
    allow_tension: null,
    allow_bearing: null,
    allow_shearout: null,
    relief_c: 0.27,
    bolts: 1,
    shear_planes: 1,
    fastener: "composite_bolted",
  }),
};
