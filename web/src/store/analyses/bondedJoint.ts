import type { BondedJointInput } from "../../lib/generated/BondedJointInput";
import type { ListedKind } from "./types";

/** Bonded joints of a laminate, `<bondedjoint>` in the file, from the core's
 *  own defaults. */
export const bondedJointKind: ListedKind<BondedJointInput> = {
  id: "bondedJoint",
  scope: "laminate",
  fileKey: "bonded_joints",
  defaultInput: () => ({
    joint_type: "single",
    load: null,
    overlap: 25,
    bond_thickness: 0.2,
    adhesive_e: null,
    adhesive_g: null,
    allow_shear: null,
    allow_peel: null,
    partner: null,
  }),
};
