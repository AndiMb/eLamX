import type { ListedKind } from "./types";

/** Beam cross-sections made of a laminate, `<profile>` in the file. */
export const profileKind: ListedKind = {
  id: "profile",
  scope: "laminate",
  fileKey: null,
  defaultInput: null,
};
