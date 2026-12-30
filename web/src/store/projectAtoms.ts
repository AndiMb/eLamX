// Opening and saving a whole project.
//
// The individual atoms already persist themselves to browser storage, which is
// what keeps a session alive across a reload. This module is about the other
// half: moving a project in and out as an `.elamx` file, so work can leave the
// browser and be opened in eLamX on the desktop.
import { atom, type Getter, type Setter, type WritableAtom } from "jotai";
import { atomWithStorage, RESET } from "jotai/utils";
import equal from "fast-deep-equal";
import type {
  BucklingInputDto,
  DeformationInputDto,
  VibrationInputDto,
  LastPlyFailureInputDto,
  PressureVesselInputDto,
  SpringInInputDto,
  CutoutInputDto,
} from "../lib/types";
import type { OptimizationInputDto, OptimizerKindId } from "../lib/types";
import type { ProjectSnapshot } from "../lib/projectFile";
import type { Variant } from "./comparisonAtoms";
import type { ImportNotice } from "../lib/webExtension";
import type { Snapshot } from "../lib/compare/snapshot";
import { comparisonVariantsAtom, snapshotsAtom } from "./comparisonAtoms";
import { stackingRuleSettingsAtom } from "./stackingRuleAtoms";
import { reportTemplatesAtom } from "./reportAtoms";
import { studiesAtom } from "./studyAtoms";
import type { StudyDef } from "../lib/study/model";
import type { ReportTemplate } from "../lib/report/model";
import type { RuleSettings } from "../lib/generated/RuleSettings";
import type { Unknown } from "../lib/generated/Unknown";
import { isStored, projectStorage, replaceProject, shownProject } from "../lib/projectStorage";
import { projectAnalysesAtom, type AnalysisEntry } from "./analysisAtoms";
import { bucklingBaseFamily, bucklingStorageKey } from "./bucklingAtoms";
import { fibresAtom, matricesAtom } from "./micromechanicsAtoms";
import { cutoutBaseFamily, cutoutStorageKey } from "./cutoutAtoms";
import {
  OPTIMIZATION_STORAGE_KEY,
  optimizationInputAtom,
  optimizationMetaAtom,
  optimizerAtom,
  resolvedOptimizationInputAtom,
  type OptimizationMeta,
} from "./optimizationAtoms";
import { springInBaseFamily, springInStorageKey } from "./springInAtoms";
import { vibrationBaseFamily, vibrationStorageKey } from "./vibrationAtoms";
import { lastPlyFailureBaseFamily, lastPlyFailureStorageKey } from "./lastPlyFailureAtoms";
import { pressureVesselBaseFamily, pressureVesselStorageKey } from "./pressureVesselAtoms";
import { deformationBaseFamily, deformationStorageKey } from "./deformationAtoms";
import {
  defaultLaminateConfig,
  laminateConfigFamily,
  laminateIdsAtom,
  removeLaminateAtom,
  type LaminateConfig,
} from "./laminateAtoms";
import { plateViewFamily } from "./plateViewAtoms";
import { materialsAtom } from "./materialsAtoms";
import { DEFAULT_LAMINATE_ID, DEFAULT_MATERIAL_ID, defaultMaterial } from "../lib/constants";
import { t } from "../i18n";

/** Stored like the laminates are. A reload keeps those, so what belongs to the
 *  same file has to stay with them - saving afterwards would drop it. */
function storedWithProject<T>(name: string, initial: T) {
  return atomWithStorage<T>(`elamx.project.${name}`, initial, projectStorage<T>(), { getOnInit: true });
}

/** Format generation of the file the session was loaded from, written back
 *  unchanged so opening and saving does not silently migrate a file. */
export const projectVersionAtom = storedWithProject<string>("version", "1");

/** Name suggested when saving; taken from the opened file. */
export const projectNameAtom = storedWithProject<string>("name", "eLamX");

/**
 * Where the open project came from, or null when it did not come from a file
 * with a path - which is every browser tab, since a page never learns one.
 *
 * Deliberately NOT persisted: a path is a fact about this machine and this
 * session, and restoring one after a reload would offer to overwrite a file
 * the reader may no longer have in mind.
 */
export const projectFilePathAtom = atom<string | null>(null);

/** Project-level sections of the opened file that no module here answers to,
 *  as raw XML. They are the user's data: without carrying them, opening a
 *  desktop project and saving it deleted whatever the desktop had put there. */
export const projectSectionsAtom = storedWithProject<unknown[]>("sections", []);

/** Attributes and elements inside the known parts of the opened file that the
 *  core does not know, carried like the sections above. */
export const projectUnknownAtom = storedWithProject<Record<string, Unknown>>("unknown", {});

/** Sandwiches of the opened file that could not be read, as raw XML. Carried for
 *  the same reason. */
export const unsupportedSandwichesAtom = storedWithProject<unknown[]>("unsupportedSandwiches", []);

/** Optimisations past the first, which the module does not show. Carried for
 *  the same reason. */
export const extraOptimizationsAtom = storedWithProject<unknown[]>("extraOptimizations", []);

/** What could not be used when the open project was read, for the user to be
 *  told about. Replaced by every open; dismissing empties it. */
export const importNoticesAtom = atom<ImportNotice[]>([]);

/** The criteria whose values the open file lacked, by the material's name: for
 *  its page. The notice names only those that a ply is checked with. */
export const filledCriteriaAtom = atom<Record<string, string[]>>({});

function usedNotices(notices: ImportNotice[], { laminates, materials }: ProjectSnapshot): ImportNotice[] {
  const used = new Set(
    laminates.flatMap(({ layers }) =>
      layers.flatMap(({ materialId, criterionId, extraCriteria = [] }) => {
        const name = materials.find((m) => m.id === materialId)?.name;
        return [criterionId, ...extraCriteria].map((criterion) => `${criterion} ${name}`);
      }),
    ),
  );
  return notices.flatMap((notice): ImportNotice[] => {
    if (notice.kind !== "missing_parameters") return [notice];
    const uses = (material: string, criterion: string) => used.has(`${criterion} ${material}`);
    const materials = notice.materials.filter((m) => notice.criteria.some((c) => uses(m, c)));
    const criteria = notice.criteria.filter((c) => notice.materials.some((m) => uses(m, c)));
    return materials.length > 0 ? [{ ...notice, materials, criteria }] : [];
  });
}

/** Whether a laminate has a stored input for a module.
 *
 *  A module's input atom answers with its default whether or not the laminate
 *  ever had that analysis, so asking the atom would write a plate-buckling
 *  analysis into every laminate of a saved file - including the ones the user
 *  never opened the module for. Storage answers the real question: a value is
 *  written when the module is edited, and when a file that had one was opened.
 */
export const hasStoredInput = isStored;

/** Everything needed to write the current session out as `.elamx`. */
export const projectSnapshotAtom = atom<ProjectSnapshot>((get) => {
  const ids = get(laminateIdsAtom);
  const laminates: LaminateConfig[] = ids.map((id) => get(laminateConfigFamily(id)));
  const bucklings: Record<string, BucklingInputDto> = {};
  const lastPlyFailures: Record<string, LastPlyFailureInputDto> = {};
  const pressureVessels: Record<string, PressureVesselInputDto> = {};
  const deformations: Record<string, DeformationInputDto> = {};
  const vibrations: Record<string, VibrationInputDto> = {};
  const springIns: Record<string, SpringInInputDto> = {};
  const cutouts: Record<string, CutoutInputDto> = {};
  // Each input is read even when nothing is stored: an atom depends on what it
  // read last time, and one not read would be missing from the file when the
  // first edit stores it.
  const collect = <T,>(into: Record<string, T>, id: string, key: string, input: T) => {
    if (hasStoredInput(key)) into[id] = input;
  };
  for (const id of ids) {
    collect(bucklings, id, bucklingStorageKey(id), get(bucklingBaseFamily(id)));
    collect(lastPlyFailures, id, lastPlyFailureStorageKey(id), get(lastPlyFailureBaseFamily(id)));
    collect(pressureVessels, id, pressureVesselStorageKey(id), get(pressureVesselBaseFamily(id)));
    collect(deformations, id, deformationStorageKey(id), get(deformationBaseFamily(id)));
    collect(vibrations, id, vibrationStorageKey(id), get(vibrationBaseFamily(id)));
    collect(springIns, id, springInStorageKey(id), get(springInBaseFamily(id)));
    collect(cutouts, id, cutoutStorageKey(id), get(cutoutBaseFamily(id)));
  }
  const meta = get(optimizationMetaAtom);
  const search = get(resolvedOptimizationInputAtom);
  return {
    materials: get(materialsAtom),
    fibres: get(fibresAtom),
    matrices: get(matricesAtom),
    laminates,
    bucklings,
    lastPlyFailures,
    pressureVessels,
    deformations,
    vibrations,
    springIns,
    cutouts,
    optimization: hasStoredInput(OPTIMIZATION_STORAGE_KEY)
      ? {
          name: meta.name,
          optimizer: get(optimizerAtom),
          angle_type: meta.angleType,
          // The resolved input and not the stored one: the material a saved
          // search names can have been deleted since, and what belongs in the
          // file is what the module would search with now.
          input: search,
          unknown: meta.unknown,
        }
      : undefined,
    extraOptimizations: get(extraOptimizationsAtom),
    version: get(projectVersionAtom),
    unsupportedSections: get(projectSectionsAtom),
    unknown: get(projectUnknownAtom),
    comparison: get(comparisonVariantsAtom),
    snapshots: get(snapshotsAtom),
    stackingRuleSettings: get(stackingRuleSettingsAtom),
    reportTemplates: get(reportTemplatesAtom),
    studies: get(studiesAtom),
    unsupportedSandwiches: get(unsupportedSandwichesAtom),
    analyses: get(projectAnalysesAtom),
  };
});

/** Which project is open, by the id it got when it was opened here. */
const documentAtom = atom(shownProject());

/** Where the projects opened before came from, by their id. Opening is a
 *  step like any other and can be undone; saving must then write to the file
 *  the work came back from, not to the one that was opened over it. */
const leftDocumentsAtom = atom<Record<string, { name: string; filePath: string | null }>>({});

/** Whether the project shown came from another window, for the user to be told. */
export const foreignProjectAtom = atom(false);

/** After another window has replaced the project: this one shows it too, and
 *  nothing of what was open here before belongs to it. */
export const takenOverAtom = atom(null, (_get, set) => {
  set(documentAtom, shownProject());
  set(leftDocumentsAtom, {});
  set(projectFilePathAtom, null);
  set(importNoticesAtom, []);
  set(foreignProjectAtom, true);
});

/** Moves to another document, remembering where the current one belongs. */
const switchDocumentAtom = atom(null, (get, set, to: string) => {
  const from = get(documentAtom);
  if (from === to) return;
  const left = { ...get(leftDocumentsAtom), [from]: { name: get(projectNameAtom), filePath: get(projectFilePathAtom) } };
  set(leftDocumentsAtom, left);
  set(documentAtom, to);
  // What an import could not use is about the file it read.
  set(importNoticesAtom, []);
  set(foreignProjectAtom, false);
  if (left[to]) {
    set(projectNameAtom, left[to].name);
    set(projectFilePathAtom, left[to].filePath);
  }
});

/** Replaces the whole session with a project read from a file.
 *
 *  Replaces rather than merges: two projects can name different materials the
 *  same way and reuse ids, so merging would produce a laminate silently
 *  pointing at the wrong material. Opening a file is opening a document.
 *
 *  All of it or nothing: a project the browser has no room for throws, and
 *  leaves the open one as it was. */
export const loadProjectAtom = atom(null, (get, set, project: ProjectSnapshot) => {
  const before = get(projectSnapshotV2Atom);
  const notices = get(importNoticesAtom);
  const id = crypto.randomUUID();
  replaceProject(
    id,
    () => putProject(get, set, id, project),
    () => {
      putSnapshot(get, set, before);
      set(importNoticesAtom, notices);
    },
  );
});

function putProject(get: Getter, set: Setter, id: string, project: ProjectSnapshot) {
  set(switchDocumentAtom, id);
  const opened = new Set(project.laminates.map((l) => l.id));
  for (const id of get(laminateIdsAtom)) {
    if (opened.has(id)) forgetModules(set, id);
    else forgetLaminate(set, id);
  }

  set(materialsAtom, project.materials);
  set(fibresAtom, project.fibres);
  set(matricesAtom, project.matrices);
  set(projectVersionAtom, project.version);
  set(projectSectionsAtom, project.unsupportedSections);
  set(projectUnknownAtom, project.unknown ?? {});
  set(extraOptimizationsAtom, project.extraOptimizations);
  // The file's comparison, or none: the columns of the project that was open
  // before point at laminates this one does not have.
  set(comparisonVariantsAtom, project.comparison ?? []);
  // The file's snapshots, or none: they are that project's pinned states.
  set(snapshotsAtom, project.snapshots ?? []);
  // The file's thresholds, or the defaults: rule settings are the project's.
  set(stackingRuleSettingsAtom, project.stackingRuleSettings ?? null);
  // The file's templates, or none: they name laminates of that project.
  set(reportTemplatesAtom, project.reportTemplates ?? []);
  // The file's studies, or none: they name laminates of that project.
  set(studiesAtom, project.studies ?? []);
  set(unsupportedSandwichesAtom, project.unsupportedSandwiches ?? []);
  set(projectAnalysesAtom, project.analyses ?? {});
  const notices = project.importNotices ?? [];
  set(importNoticesAtom, usedNotices(notices, project));
  set(
    filledCriteriaAtom,
    Object.fromEntries(notices.flatMap((n) => (n.kind === "missing_parameters" ? n.materials.map((m) => [m, n.criteria] as const) : []))),
  );
  if (project.optimization) {
    set(optimizationInputAtom, project.optimization.input);
    set(optimizerAtom, project.optimization.optimizer);
    set(optimizationMetaAtom, {
      name: project.optimization.name,
      angleType: project.optimization.angle_type,
      ...(project.optimization.unknown ? { unknown: project.optimization.unknown } : {}),
    });
  } else {
    // The file's search, or none: this one is the other project's, and would
    // be saved with the file.
    set(optimizationInputAtom, RESET);
    set(optimizerAtom, RESET);
    set(optimizationMetaAtom, RESET);
  }

  for (const config of project.laminates) {
    set(laminateConfigFamily(config.id), config);
    const buckling = project.bucklings[config.id];
    if (buckling) set(bucklingBaseFamily(config.id), buckling);
    const lastPlyFailure = project.lastPlyFailures[config.id];
    if (lastPlyFailure) set(lastPlyFailureBaseFamily(config.id), lastPlyFailure);
    const pressureVessel = project.pressureVessels[config.id];
    if (pressureVessel) set(pressureVesselBaseFamily(config.id), pressureVessel);
    const deformation = project.deformations[config.id];
    if (deformation) set(deformationBaseFamily(config.id), deformation);
    const vibration = project.vibrations[config.id];
    if (vibration) set(vibrationBaseFamily(config.id), vibration);
    const springIn = project.springIns[config.id];
    if (springIn) set(springInBaseFamily(config.id), springIn);
    const cutout = project.cutouts[config.id];
    if (cutout) set(cutoutBaseFamily(config.id), cutout);
  }
  set(
    laminateIdsAtom,
    project.laminates.map((l) => l.id),
  );
}

/** A project as a first start has it: one material, one laminate, nothing
 *  else. */
export function emptyProject(): ProjectSnapshot {
  return {
    materials: [defaultMaterial()],
    fibres: [],
    matrices: [],
    laminates: [
      defaultLaminateConfig(
        DEFAULT_LAMINATE_ID,
        t("default.laminateName", { nr: 1 }),
        DEFAULT_MATERIAL_ID,
      ),
    ],
    bucklings: {},
    lastPlyFailures: {},
    pressureVessels: {},
    deformations: {},
    vibrations: {},
    springIns: {},
    cutouts: {},
    extraOptimizations: [],
    version: "1",
    unsupportedSections: [],
    comparison: [],
    snapshots: [],
  };
}

/** Starts over with an empty project - opening a document that has nothing
 *  in it yet, with everything that opening means for the session. */
export const newProjectAtom = atom(null, (_get, set) => {
  set(loadProjectAtom, emptyProject());
  set(projectNameAtom, "eLamX");
  set(projectFilePathAtom, null);
});

/**
 * Clears everything stored for a laminate that is gone, its modules' inputs
 * included - or the stored inputs would outlive it, one set per laminate
 * ever deleted.
 *
 * RESET and not `atomFamily.remove`: removing drops the atom from the family
 * while every derived atom goes on listening to it. A laminate that came back
 * under the same id - an undone deletion, the same file opened again - then
 * had a fresh atom nobody was listening to, and its results stood still.
 */
function forgetLaminate(set: Setter, id: string) {
  set(laminateConfigFamily(id), RESET);
  forgetModules(set, id);
}

function forgetModules(set: Setter, id: string) {
  for (const module of MODULE_KEYS) set(MODULES[module].family(id), RESET);
  set(plateViewFamily(id), RESET);
}

/** Deletes a laminate with everything its modules stored for it. */
export const deleteLaminateAtom = atom(null, (_get, set, id: string) => {
  set(removeLaminateAtom, id);
  forgetModules(set, id);
});

// ---------------------------------------------------------------------------
// The whole project as one value, and putting one back: what undo works with.
// ---------------------------------------------------------------------------

/** One laminate's analysis inputs, by module. `null` is "not configured": the
 *  laminate never had that analysis, which is a state of its own - the input
 *  atom would answer with its default either way (see `hasStoredInput`). */
export interface ModuleInputs {
  buckling: BucklingInputDto | null;
  lastPlyFailure: LastPlyFailureInputDto | null;
  pressureVessel: PressureVesselInputDto | null;
  deformation: DeformationInputDto | null;
  vibration: VibrationInputDto | null;
  springIn: SpringInInputDto | null;
  cutout: CutoutInputDto | null;
}

type ModuleKey = keyof ModuleInputs;

// A family's atom, typed loosely enough to share one table: every module's
// input atom is an atomWithStorage that takes a value or RESET.
type InputAtom = WritableAtom<unknown, [unknown], void>;

interface ModuleStore {
  family: (id: string) => InputAtom;
  key: (id: string) => string;
}

function moduleStore<T>(
  family: (id: string) => WritableAtom<T, never[], void>,
  key: (id: string) => string,
): ModuleStore {
  return {
    family: family as unknown as (id: string) => InputAtom,
    key,
  };
}

const MODULES: Record<ModuleKey, ModuleStore> = {
  buckling: moduleStore(bucklingBaseFamily, bucklingStorageKey),
  lastPlyFailure: moduleStore(lastPlyFailureBaseFamily, lastPlyFailureStorageKey),
  pressureVessel: moduleStore(pressureVesselBaseFamily, pressureVesselStorageKey),
  deformation: moduleStore(deformationBaseFamily, deformationStorageKey),
  vibration: moduleStore(vibrationBaseFamily, vibrationStorageKey),
  springIn: moduleStore(springInBaseFamily, springInStorageKey),
  cutout: moduleStore(cutoutBaseFamily, cutoutStorageKey),
};

const MODULE_KEYS = Object.keys(MODULES) as ModuleKey[];

/**
 * The project as the user edits it, in one value.
 *
 * Unlike `ProjectSnapshot`, which is shaped for writing a file, this is shaped
 * for putting back: every module input of every laminate with "not
 * configured" as its own value, the optimisation as stored rather than as
 * resolved, and the web-only parts of the project beside them. What it leaves
 * out on purpose is everything about the session rather than the project -
 * what is selected and shown. The file path and the project's name stay out as
 * well; only which opened project it is belongs to it (`document`).
 */
export interface ProjectSnapshotV2 {
  document: string;
  materials: ProjectSnapshot["materials"];
  fibres: ProjectSnapshot["fibres"];
  matrices: ProjectSnapshot["matrices"];
  laminates: LaminateConfig[];
  /** By laminate id. */
  modules: Record<string, ModuleInputs>;
  optimization: {
    /** `null` when no search was ever set up - see `hasStoredInput`. */
    input: OptimizationInputDto | null;
    optimizer: OptimizerKindId;
    meta: OptimizationMeta;
  };
  extraOptimizations: unknown[];
  unsupportedSections: unknown[];
  /** Optional so that a snapshot from before it existed restores none. */
  unknown?: Record<string, Unknown>;
  version: string;
  comparison: Variant[];
  /** The pinned states. Optional so that a snapshot from before they
   *  existed restores none. */
  snapshots?: Snapshot[];
  /** The stacking-rule thresholds, null for the defaults. Optional so that a
   *  snapshot from before the rules existed restores the defaults. */
  stackingRuleSettings?: RuleSettings | null;
  /** The saved report templates. Optional so that a snapshot from before
   *  they existed restores none. */
  reportTemplates?: ReportTemplate[];
  /** The study definitions. Optional so that a snapshot from before they
   *  existed restores none. */
  studies?: StudyDef[];
  unsupportedSandwiches?: unknown[];
  /** Analyses of the project as a whole, by kind (see ./analyses). */
  analyses?: Record<string, AnalysisEntry[]>;
}

function readModules(get: Getter, id: string): ModuleInputs {
  const inputs: Partial<Record<ModuleKey, unknown>> = {};
  for (const module of MODULE_KEYS) {
    const { family, key } = MODULES[module];
    // Read even when nothing is stored, and only then ask storage. A derived
    // atom depends on what it read last time: skipping the read for an
    // unconfigured module would leave the snapshot deaf to the edit that
    // configures it, and undo would never see that step.
    const value = get(family(id));
    inputs[module] = hasStoredInput(key(id)) ? value : null;
  }
  return inputs as ModuleInputs;
}

export const projectSnapshotV2Atom = atom<ProjectSnapshotV2>((get) => {
  const ids = get(laminateIdsAtom);
  const modules: Record<string, ModuleInputs> = {};
  for (const id of ids) modules[id] = readModules(get, id);
  // Read unconditionally, for the same reason as a module's input.
  const searchInput = get(optimizationInputAtom);
  return {
    document: get(documentAtom),
    materials: get(materialsAtom),
    fibres: get(fibresAtom),
    matrices: get(matricesAtom),
    laminates: ids.map((id) => get(laminateConfigFamily(id))),
    modules,
    optimization: {
      input: hasStoredInput(OPTIMIZATION_STORAGE_KEY) ? searchInput : null,
      optimizer: get(optimizerAtom),
      meta: get(optimizationMetaAtom),
    },
    extraOptimizations: get(extraOptimizationsAtom),
    unsupportedSections: get(projectSectionsAtom),
    unknown: get(projectUnknownAtom),
    version: get(projectVersionAtom),
    comparison: get(comparisonVariantsAtom),
    snapshots: get(snapshotsAtom),
    stackingRuleSettings: get(stackingRuleSettingsAtom),
    // Read unconditionally, like everything else here.
    reportTemplates: get(reportTemplatesAtom),
    studies: get(studiesAtom),
    unsupportedSandwiches: get(unsupportedSandwichesAtom),
    analyses: get(projectAnalysesAtom),
  };
});

/** Sets an atom only if the value differs, by content. */
function setIfChanged<T>(get: Getter, set: Setter, target: WritableAtom<T, [T], void>, value: T) {
  if (!equal(get(target), value)) set(target, value);
}

/** Puts one module input back: a value, or "not configured". */
function restoreInput(get: Getter, set: Setter, module: ModuleKey, id: string, value: unknown) {
  const { family, key } = MODULES[module];
  const stored = hasStoredInput(key(id));
  if (value === null) {
    // RESET removes the storage key, which is what "not configured" is.
    if (stored) set(family(id), RESET);
  } else if (!stored || !equal(get(family(id)), value)) {
    set(family(id), value);
  }
}

/**
 * Puts a `ProjectSnapshotV2` back - the undo counterpart of `loadProjectAtom`.
 *
 * Two differences from opening a file. It sets only what differs, compared by
 * content: every atom set is a recomputation downstream, and an undo that
 * touched every laminate would re-run every open module, buckling included.
 * And it leaves the session alone - file path, project name, what is shown -
 * unless it goes back over the opening of a file.
 */
export const restoreProjectAtom = atom(null, (get, set, snapshot: ProjectSnapshotV2) => {
  const before = get(projectSnapshotV2Atom);
  replaceProject(
    snapshot.document,
    () => putSnapshot(get, set, snapshot),
    () => putSnapshot(get, set, before),
  );
});

function putSnapshot(get: Getter, set: Setter, snapshot: ProjectSnapshotV2) {
  set(switchDocumentAtom, snapshot.document);
  setIfChanged(get, set, materialsAtom, snapshot.materials);
  setIfChanged(get, set, fibresAtom, snapshot.fibres);
  setIfChanged(get, set, matricesAtom, snapshot.matrices);
  setIfChanged(get, set, projectVersionAtom, snapshot.version);
  setIfChanged(get, set, projectSectionsAtom, snapshot.unsupportedSections);
  setIfChanged(get, set, projectUnknownAtom, snapshot.unknown ?? {});
  setIfChanged(get, set, extraOptimizationsAtom, snapshot.extraOptimizations);
  setIfChanged(get, set, comparisonVariantsAtom, snapshot.comparison);
  setIfChanged(get, set, snapshotsAtom, snapshot.snapshots ?? []);
  setIfChanged(get, set, stackingRuleSettingsAtom, snapshot.stackingRuleSettings ?? null);
  setIfChanged(get, set, reportTemplatesAtom, snapshot.reportTemplates ?? []);
  setIfChanged(get, set, studiesAtom, snapshot.studies ?? []);
  setIfChanged(get, set, unsupportedSandwichesAtom, snapshot.unsupportedSandwiches ?? []);
  setIfChanged(get, set, projectAnalysesAtom, snapshot.analyses ?? {});

  const optimization = snapshot.optimization;
  const searchStored = hasStoredInput(OPTIMIZATION_STORAGE_KEY);
  if (optimization.input === null) {
    if (searchStored) set(optimizationInputAtom, RESET);
  } else if (!searchStored || !equal(get(optimizationInputAtom), optimization.input)) {
    set(optimizationInputAtom, optimization.input);
  }
  setIfChanged(get, set, optimizerAtom, optimization.optimizer);
  setIfChanged(get, set, optimizationMetaAtom, optimization.meta);

  // Laminates the snapshot does not have go the way a deleted one goes.
  const keep = new Set(snapshot.laminates.map((l) => l.id));
  const listed = new Set(get(laminateIdsAtom));
  for (const id of listed) {
    if (keep.has(id)) continue;
    forgetLaminate(set, id);
  }

  // Before the id list, so a laminate brought back has its data by the time
  // anything lists it.
  for (const config of snapshot.laminates) {
    // One that is not listed is not listened to either: its atom may still
    // hold what the storage has lost to another window.
    if (listed.has(config.id)) setIfChanged(get, set, laminateConfigFamily(config.id), config);
    else set(laminateConfigFamily(config.id), config);
    const modules = snapshot.modules[config.id];
    for (const module of MODULE_KEYS) {
      restoreInput(get, set, module, config.id, modules?.[module] ?? null);
    }
  }
  setIfChanged(
    get,
    set,
    laminateIdsAtom,
    snapshot.laminates.map((l) => l.id),
  );
}
