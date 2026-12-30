import type { ProfileInput } from "../../lib/generated/ProfileInput";
import type { ListedKind } from "./types";

/** Profiles whose webs are of a laminate, `<profile>` in the file, from the
 *  core's own defaults. */
export const profileKind: ListedKind<ProfileInput> = {
  id: "profile",
  scope: "laminate",
  fileKey: "profiles",
  defaultInput: () => ({
    shape: "i",
    web_height: 50,
    flange_width_top: 30,
    flange_width_bottom: 30,
    length: 500,
    fixity: 1,
    force_n: 0,
    moment_y: 0,
    moment_z: 0,
    torque: 0,
    flange: null,
  }),
};
