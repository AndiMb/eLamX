import type { Getter } from "jotai";
import type { SandwichPanel } from "../../lib/generated/SandwichPanel";
import type { SandwichInput } from "../../lib/generated/SandwichInput";
import type { SandwichMesh } from "../../lib/generated/SandwichMesh";
import { MOBILE_QUERY } from "../../lib/breakpoints";
import { laminateConfigFamily, laminateIdsAtom } from "../laminateAtoms";
import type { ListedKind } from "./types";

/** The core's own defaults (checked in ../../lib/modules/client.test.ts), here
 *  so that a new sandwich need not wait for its module to load. */
export function defaultSandwichInput(mesh: SandwichMesh = "medium"): SandwichInput {
  return {
    structure: "plate",
    mesh,
    edges: ["simple", "simple", "simple", "simple"],
    length: 500,
    width: 300,
    core_thickness: 20,
    core_angle: 0,
    pressure: 0.01,
    nx: 0,
    ny: 0,
    nxy: 0,
    support_span: 400,
    load_span: 0,
    force: 1000,
    pad_width: 10,
    core_el: 70,
    core_ew: 70,
    core_et: 70,
    core_nulw: 0.3,
    core_glw: 20,
    core_glt: 20,
    core_gwt: 20,
    core_tension: 1.8,
    core_compression: 0.9,
    core_shear_l: 0.76,
    core_shear_w: 0.76,
    core_density: 6e-11,
    core_cell: 0,
  };
}

/** A phone has neither the memory nor the time for more. */
const onPhone = () => typeof window !== "undefined" && window.matchMedia?.(MOBILE_QUERY).matches;

/** eLamX starts with the first laminate by name. */
function firstLaminate(get: Getter): string | null {
  const names = get(laminateIdsAtom).map((id) => ({ id, name: get(laminateConfigFamily(id)).name }));
  return names.sort((a, b) => a.name.localeCompare(b.name))[0]?.id ?? null;
}

/** Sandwich panels. eLamX keeps them beside the laminates, not under one. */
export const sandwichKind: ListedKind<SandwichPanel> = {
  id: "sandwich",
  scope: "project",
  fileKey: "sandwiches",
  defaultInput: (get) => ({
    upper_laminate: get ? firstLaminate(get) : null,
    lower_laminate: null,
    mirrored: true,
    // The load is for the user to enter.
    values: { ...defaultSandwichInput(onPhone() ? "coarse" : "medium"), pressure: 0, force: 0 },
  }),
};
