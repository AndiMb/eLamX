// Fibres, matrices, and keeping the materials built from them up to date.
//
// A fibre and a matrix are not ply materials: they exist only to be combined
// into one, which is why they are their own catalogs rather than entries in
// `materialsAtom`. eLamX keeps them apart the same way, in their own
// `<fibres>` and `<matrices>` sections of the project file.
//
// The five properties a micromechanic material predicts are stored ON the
// material, not computed where they are read. That is the original's own
// arrangement - the file carries the computed numbers - and it is what keeps
// every analysis in the app able to ignore micromechanics entirely. What it
// costs is this module's second job: whenever a fibre, a matrix or a model
// choice changes, the materials that depend on it have to be recomputed.
import { projectStorage } from "../lib/projectStorage";
import { atom } from "jotai";
import { atomWithStorage } from "jotai/utils";
import equal from "fast-deep-equal";
import { elamx } from "../lib/wasm";
import { materialsAtom } from "./materialsAtoms";
import type { FibreDto, MatrixMaterialDto, MaterialDto } from "../lib/types";

export const fibresAtom = atomWithStorage<FibreDto[]>("elamx.fibres", [], projectStorage<FibreDto[]>());
export const matricesAtom = atomWithStorage<MatrixMaterialDto[]>("elamx.matrices", [], projectStorage<MatrixMaterialDto[]>());

/** Whether what is being written follows from an edit and is none itself. As a
 *  step of its own in the history an undo would take back only that, and it
 *  would be calculated again at once. */
export const derivedWrite = { active: false };

/**
 * Recomputes every micromechanic material and writes the result back, or does
 * nothing if nothing moved.
 *
 * The comparison before writing is what stops this from looping: it runs after
 * a material changes, and writing an identical list would make it run again.
 *
 * A material whose fibre or matrix has been deleted makes the core refuse the
 * whole call. It is left alone rather than reset - the numbers it last had are
 * the last ones that meant anything, and the material page says which
 * constituent is missing.
 */
export const recomputeMicromechanicsAtom = atom(null, async (get, set) => {
  const materials = get(materialsAtom);
  if (!materials.some((m) => m.micro)) return;

  const request = JSON.stringify({
    materials,
    fibres: get(fibresAtom),
    matrices: get(matricesAtom),
  });

  let resolved: MaterialDto[];
  try {
    // One slot for the whole catalogue, because that is what the call
    // resolves: editing a fibre while the previous edit is still queued should
    // resolve once, against the newer constituents.
    resolved = JSON.parse(
      await elamx.resolve_micromechanics(request, "materials"),
    ) as MaterialDto[];
  } catch (error) {
    if (import.meta.env?.DEV) console.error("resolve_micromechanics", error);
    return;
  }

  // Edited in the meantime: this answer would take the edit back, and the edit
  // has already asked for the next one.
  if (get(materialsAtom) !== materials) return;
  if (!equal(resolved, materials)) {
    derivedWrite.active = true;
    try {
      set(materialsAtom, resolved);
    } finally {
      derivedWrite.active = false;
    }
  }
});

/**
 * Waits until the materials fit their fibres and matrices, for whoever writes
 * the project down: right after an edit they still have the properties from
 * before it. An answer overtaken by another edit is asked for again.
 */
export const settleMicromechanicsAtom = atom(null, async (get, set) => {
  const inputs = () => [get(materialsAtom), get(fibresAtom), get(matricesAtom)];
  for (let round = 0; round < 10; round++) {
    const before = inputs();
    await set(recomputeMicromechanicsAtom);
    if (inputs().every((value, i) => value === before[i])) return;
  }
});

/** Which materials are built on this fibre or matrix - what a delete has to
 *  warn about, and what a rename is visible in. */
export const dependentMaterialsAtom = atom((get) => {
  const materials = get(materialsAtom);
  return (constituentId: string) =>
    materials.filter(
      (m) => m.micro?.fibre_id === constituentId || m.micro?.matrix_id === constituentId,
    );
});
