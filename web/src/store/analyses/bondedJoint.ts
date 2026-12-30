import type { ListedKind } from "./types";

/** Bonded joints of a laminate, `<bondedjoint>` in the file. */
export const bondedJointKind: ListedKind = {
  id: "bondedJoint",
  scope: "laminate",
  fileKey: null,
  defaultInput: null,
};
