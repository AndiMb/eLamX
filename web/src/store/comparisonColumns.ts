// The columns of the comparison, each with everything its rows need.
//
// One atom for all of them: which rows differ can only be said by looking at
// every column at once, and inside an atom a loop over the columns is just a
// loop, where hooks per column would break as soon as one is removed.
import { atom } from "jotai";
import { expandedStack, shortStackNotation } from "../lib/angleStack";
import { strengthVerdict, type StrengthVerdict } from "../lib/strengthVerdict";
import { lackingStrengths } from "../lib/study/evaluate";
import type { CltResponse, LaminateDto, MaterialDto } from "../lib/types";
import { comparisonLoadChoiceAtom, comparisonVariantsAtom, snapshotsAtom, type Variant } from "./comparisonAtoms";
import type { CltRequest } from "../lib/types";
import { buildCltRequest, columnKey, laminateDtoOf, loadableVariantFamily, loadCaseByIdFamily } from "./derivedAtoms";
import { isLoaded, laminateConfigFamily, loadCasesOf, type LoadCase } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";
import { figureKey, moduleFigureFamily, MODULE_FIGURES, visibleModuleFiguresAtom, type ModuleFigureId } from "./moduleFigureAtoms";

export interface CompareColumn {
  key: string;
  variant: Variant;
  laminateName: string;
  loadCaseName: string;
  notation: string;
  plies: number;
  thickness: number;
  dofValues: number[];
  useStrain: boolean[];
  deltaT: number;
  deltaH: number;
  keepHygrothermalConstant?: boolean;
  transverse?: LoadCase["transverse"];
  result: CltResponse | null;
  /** What that is the answer to. */
  request: CltRequest;
  /** Why there is no result, when the core refused. */
  error: string | null;
  verdict: StrengthVerdict | null;
  /** Names of the materials that lack a strength their criteria need. */
  missing: string[];
  /** The same of those the verdict lacks: the shear needs more. */
  unjudged: string[];
  /** Null while there is no result, and where a ply has no density: a sum
   *  that leaves plies out would pass for a lighter laminate. */
  areaWeight: number | null;
  /** Of a snapshot: what was recorded then, for it keeps no module inputs. */
  figures: Partial<Record<ModuleFigureId, number | null>>;
}

/** The one load every column is calculated with, or null where each has its
 *  own. Left open, it is that of the first column that has a load - unless one
 *  laminate stands there with two load cases, which are then what is
 *  compared. */
export const comparisonLoadAtom = atom((get): LoadCase | null => {
  const choice = get(comparisonLoadChoiceAtom);
  if (choice === "own") return null;
  const chosen = choice && get(loadCaseByIdFamily(choice));
  if (chosen) return chosen;
  const laminates = get(comparisonVariantsAtom).filter((v) => !v.snapshotId);
  if (new Set(laminates.map((v) => v.laminateId)).size < laminates.length) return null;
  const cases = laminates.flatMap((v) => get(loadCaseByIdFamily(v.loadCaseId)) ?? []);
  return cases.find(isLoaded) ?? cases[0] ?? null;
});

/** Whether load cases are chosen, or laminates. With nothing chosen yet there
 *  is no load either, and laminates are what it starts with. */
export const comparesLoadCasesAtom = atom(
  (get) =>
    get(comparisonLoadChoiceAtom) === "own" || (get(comparisonLoadAtom) === null && get(comparisonVariantsAtom).length > 0),
);

export const compareColumnsAtom = atom((get): CompareColumn[] => {
  const common = get(comparisonLoadAtom);
  const materials = get(materialsAtom);
  const snapshots = get(snapshotsAtom);
  const shown = get(visibleModuleFiguresAtom);

  return get(comparisonVariantsAtom).map((variant) => {
    const key = columnKey(common ? { ...variant, loadCaseId: common.id } : variant);
    const snapshot = variant.snapshotId ? snapshots.find((s) => s.id === variant.snapshotId) : undefined;
    let laminate: LaminateDto;
    let used: MaterialDto[];
    let load: Pick<CompareColumn, "laminateName" | "loadCaseName" | "dofValues" | "useStrain" | "deltaT" | "deltaH" | "keepHygrothermalConstant" | "transverse">;
    if (snapshot) {
      const c = snapshot.load_case;
      laminate = snapshot.laminate;
      used = snapshot.materials;
      load = {
        laminateName: snapshot.name,
        loadCaseName: c.name,
        dofValues: c.dof_values,
        useStrain: c.use_strain,
        deltaT: c.delta_t,
        deltaH: c.delta_h,
        keepHygrothermalConstant: c.keep_hygrothermal_constant,
        transverse: c.transverse,
      };
    } else {
      const config = get(laminateConfigFamily(variant.laminateId));
      const cases = loadCasesOf(config);
      const c = cases.find((x) => x.id === variant.loadCaseId) ?? cases[0];
      laminate = laminateDtoOf(config);
      used = materials;
      load = {
        laminateName: config.name,
        loadCaseName: c.name,
        dofValues: c.dofValues,
        useStrain: c.useStrain,
        deltaT: c.deltaT,
        deltaH: c.deltaH,
        keepHygrothermalConstant: c.keepHygrothermalConstant,
        transverse: c.transverse,
      };
    }
    if (common) {
      const { name, dofValues, useStrain, deltaT, deltaH, keepHygrothermalConstant, transverse } = common;
      load = { laminateName: load.laminateName, loadCaseName: name, dofValues, useStrain, deltaT, deltaH, keepHygrothermalConstant, transverse };
    }

    const byId = Object.fromEntries(used.map((m) => [m.id, m]));
    const state = get(loadableVariantFamily(key));
    const result = state.state === "hasData" ? state.data : null;
    const missing = lackingStrengths(laminate, byId);
    const verdict = result && strengthVerdict(result, byId);
    const nameOf = (id: string) => byId[id]?.name ?? id;
    const figures: CompareColumn["figures"] = {};
    for (const id of shown) {
      const value = variant.snapshotId
        ? (snapshot?.key_figures[id] ?? null)
        : get(moduleFigureFamily(figureKey(id, variant.laminateId)));
      // Last ply failure divides by the same strengths.
      const needsStrengths = MODULE_FIGURES.find((f) => f.id === id)?.module === "lastPlyFailure";
      figures[id] = needsStrengths && missing.length > 0 ? null : value;
    }
    const angles = laminate.layers.map((l) => l.angle);
    return {
      key,
      variant,
      ...load,
      notation: shortStackNotation(angles, laminate.symmetric, laminate.with_middle_layer),
      ...expandedStack(
        laminate.layers.map((l) => l.thickness),
        laminate.symmetric,
        laminate.with_middle_layer,
      ),
      result,
      error: state.state === "hasError" ? (state.error instanceof Error ? state.error.message : String(state.error)) : null,
      request: buildCltRequest(laminate, Object.fromEntries(used.filter((m) => laminate.layers.some((l) => l.material_id === m.id)).map((m) => [m.id, m])), {
        ...load,
        id: "",
        name: load.loadCaseName,
        dofValues: [...load.dofValues],
        useStrain: [...load.useStrain],
      }),
      verdict,
      missing: missing.map(nameOf),
      unjudged: verdict?.state === "missingStrengths" ? verdict.materialIds.map(nameOf) : [],
      areaWeight: result && laminate.layers.every((l) => (byId[l.material_id]?.rho ?? 0) > 0) ? result.area_weight : null,
      figures,
    };
  });
});
