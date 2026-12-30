// Translation between the app's state and an `.elamx` project file.
//
// `.elamx` is the original desktop program's format and stays this app's
// format too, so a project moves between the two in either direction. The XML
// itself is parsed and written by the Rust core (see elamx-core's `project`
// module), which is where the Java class names, element order and number
// formatting live - this file only maps the resulting Project structure onto
// the atoms the UI edits.
//
// What this app does not model yet is carried through untouched rather than
// dropped: sections no module here answers to. Analyses beyond the first of
// each kind travel the same way and are shown (see store/analysisAtoms.ts). Load cases are not among them - every <calculation> in the file
// becomes a real load case. See `CarryOver` in store/laminateAtoms.ts.

import type { ReportTemplate } from "./report/model";
import { fromFileTemplate, toFileTemplate } from "../store/reportAtoms";
import { LISTED_KINDS, type AnalysisEntry } from "../store/analyses";
import { elamx } from "./wasm";
import { levelsDto, withChecks, type CriterionCheck } from "./criteriaList";
import type { TransverseForces } from "./generated/TransverseForces";
import { DEFAULT_CRITERION_ID, LOAD_FIELDS, STRAIN_FIELDS, type LayerRow } from "./constants";
import {
  CRITERIA,
  type BucklingInputDto,
  type CriterionId,
  type LastPlyFailureInputDto,
  type FibreDto,
  type MaterialDto,
  type MatrixMaterialDto,
  type VibrationInputDto,
  type DeformationInputDto,
  type PressureVesselInputDto,
  type SpringInInputDto,
  type CutoutInputDto,
  type OptimizationInputDto,
  type OptimizerKindId,
} from "./types";
import { withoutUnknownReserve } from "./compare/knownFigures";
import type { ComparisonVariant } from "./generated/ComparisonVariant";
import type { ImportNotice as CoreImportNotice } from "./generated/ImportNotice";
import type { WebExtension } from "./generated/WebExtension";
import type { Unknown } from "./generated/Unknown";
import type { RuleSettings } from "./generated/RuleSettings";
import type { Variant } from "../store/comparisonAtoms";
import { fromFileStudy, toFileStudy, type DroppedStudyRef, type StudyDef } from "./study/model";
import type { ImportNotice } from "./webExtension";
import type { Snapshot } from "./generated/Snapshot";
import type { NamedSandwich } from "./generated/NamedSandwich";
import type { SavedDraping } from "./generated/SavedDraping";
import {
  defaultLaminateConfig,
  unsavedLoadCaseId,
  type LaminateConfig,
  type LoadCase,
} from "../store/laminateAtoms";

/** What eLamX calls the first calculation of each kind. It stands in the file
 *  for one that was never named, and is read as that: on screen such a one is
 *  called what its module is called. */
const UNNAMED = {
  buckling: "Plattenbeulen",
  lastPlyFailure: "Last Ply Failure",
  pressureVessel: "Drucktank",
  deformation: "Plattenverformung",
  vibration: "Plattenschwingung",
  springIn: "Spring-In",
  cutout: "Ausschnitt",
} as const;
const givenName = (name: string | undefined, unnamed: string) => (name === unnamed ? undefined : name);

/** The shape elamx-core's `project::Project` serialises to. Only the parts
 *  this app reads are typed; the rest travels as `unknown` and is written
 *  back unchanged. */
interface ProjectDto {
  version: string;
  materials: MaterialDto[];
  fibres: FibreDto[];
  matrices: MatrixMaterialDto[];
  laminates: ProjectLaminateDto[];
  optimizations?: OptimizationEntryDto[];
  /** Project-level sections as raw XML - the ones the core does not model and
   *  this app does not touch, carried so that saving a desktop project does
   *  not delete work the desktop put there. */
  unsupported_sections?: unknown[];
  /** Attributes and elements the core does not know on the root, the sections
   *  and everything with an id, by a key of its own. Carried like the
   *  sections; `unknown` on an analysis is the same for that analysis. */
  unknown?: Record<string, Unknown>;
  sandwiches?: NamedSandwich[];
  /** Sandwiches the core could not read, as raw XML. */
  unsupported_sandwiches?: unknown[];
  /** `<webExtension>`: what only this app uses, read by the core. */
  web_extension?: WebExtension | null;
  /** What the core could not use - filled on read, ignored on write. */
  import_notices?: CoreImportNotice[];
  [listedKind: string]: unknown;
}

interface ProjectLaminateDto {
  laminate: LaminateDto;
  calculations: CalculationDto[];
  bucklings: BucklingEntryDto[];
  last_ply_failures: LastPlyFailureEntryDto[];
  pressure_vessels: PressureVesselEntryDto[];
  deformations: DeformationEntryDto[];
  vibrations?: VibrationEntryDto[];
  spring_ins?: SpringInEntryDto[];
  cutouts?: CutoutEntryDto[];
  unsupported_modules?: unknown[];
  /** The kinds kept as lists, under their `fileKey` - see store/analyses. */
  [listedKind: string]: unknown;
}

interface LaminateDto {
  id: string;
  name: string;
  layers: LayerDto[];
  symmetric: boolean;
  with_middle_layer: boolean;
  invert_z: boolean;
  offset: number;
}

interface LayerDto {
  id: string;
  name: string;
  angle: number;
  thickness: number;
  material_id: string;
  criterion_id: string | null;
  /** Absent in a JSON written before extra criteria existed. */
  extra_criteria?: string[];
  criterion_level?: number;
  extra_levels?: number[];
}

interface CalculationDto {
  name: string;
  loads: Record<string, number>;
  strains: Record<string, number>;
  use_strain: boolean[];
  keep_hygrothermal_constant?: boolean;
  transverse?: TransverseForces;
  unknown?: Unknown;
}

interface BucklingEntryDto {
  name: string;
  input: BucklingInputDto;
  unknown?: Unknown;
}

interface LastPlyFailureEntryDto {
  name: string;
  input: LastPlyFailureInputDto;
  unknown?: Unknown;
}

interface PressureVesselEntryDto {
  name: string;
  input: PressureVesselInputDto;
  unknown?: Unknown;
}

interface DeformationEntryDto {
  name: string;
  input: DeformationInputDto;
  unknown?: Unknown;
}

interface VibrationEntryDto {
  name: string;
  input: VibrationInputDto;
  unknown?: Unknown;
}

interface SpringInEntryDto {
  name: string;
  input: SpringInInputDto;
  unknown?: Unknown;
}

interface CutoutEntryDto {
  name: string;
  input: CutoutInputDto;
  unknown?: Unknown;
}

/** The optimisation is the one module that hangs off the project rather than
 *  off a laminate - it searches for a stacking sequence, so it has none yet.
 *  `angle_type` is the file's memory of which angle preset was picked; this
 *  app has no preset list, and carries the number so the desktop still opens
 *  on the preset the user chose. */
interface OptimizationEntryDto {
  name: string;
  optimizer: OptimizerKindId;
  angle_type: number;
  input: OptimizationInputDto;
  unknown?: Unknown;
}

/** The lists of the newer kinds, out of the JSON of a laminate or a project.
 *  Undefined when there are none, so that nothing changes for a file without. */
function readListed(scope: "laminate" | "project", from: Record<string, unknown>): Record<string, AnalysisEntry[]> | undefined {
  const lists = LISTED_KINDS.filter((k) => k.scope === scope && k.fileKey !== null)
    .map((k) => [k.id, (from[k.fileKey!] ?? []) as AnalysisEntry[]] as const)
    .filter(([, entries]) => entries.length > 0);
  return lists.length > 0 ? Object.fromEntries(lists) : undefined;
}

/** The reverse. */
function writeListed(scope: "laminate" | "project", lists: Record<string, AnalysisEntry[]> | undefined): Record<string, AnalysisEntry[]> {
  return Object.fromEntries(
    LISTED_KINDS.filter((k) => k.scope === scope && k.fileKey !== null && lists?.[k.id]?.length).map((k) => [k.fileKey!, lists![k.id]]),
  );
}

/** A whole session: what a file turns into on open, and what a save turns
 *  back into a file. The same shape in both directions on purpose - anything
 *  that survives one has to survive the other. */
export interface ProjectSnapshot {
  materials: MaterialDto[];
  /** The constituents a micromechanic material is built from. Their own
   *  catalogs, as in the file: they are not ply materials. */
  fibres: FibreDto[];
  matrices: MatrixMaterialDto[];
  laminates: LaminateConfig[];
  bucklings: Record<string, BucklingInputDto>;
  lastPlyFailures: Record<string, LastPlyFailureInputDto>;
  pressureVessels: Record<string, PressureVesselInputDto>;
  deformations: Record<string, DeformationInputDto>;
  vibrations: Record<string, VibrationInputDto>;
  springIns: Record<string, SpringInInputDto>;
  cutouts: Record<string, CutoutInputDto>;
  /** The first optimisation in the file, which is the one the module shows.
   *  Absent when the file had none and nothing has been searched for. */
  optimization?: OptimizationEntryDto;
  /** Further optimisations from the file. The module shows one at a time, so
   *  the rest are carried rather than shown. */
  extraOptimizations: unknown[];
  version: string;
  /** Project-level sections carried through untouched - see ProjectDto. */
  unsupportedSections: unknown[];
  /** What the core does not know inside what it does - see ProjectDto.
   *  Optional so that a snapshot written before it existed still reads. */
  unknown?: Record<string, Unknown>;
  /** The comparison page's columns. In the file since `<webExtension>`
   *  gave them a place; before that they lived in browser storage only. */
  comparison: Variant[];
  /** Pinned laminate states (F4.3). Optional so that a snapshot of the
   *  session written before they existed still reads. */
  snapshots?: Snapshot[];
  /** The thresholds of the stacking-rule check, or null for the defaults.
   *  Optional so that a snapshot written before the check existed still
   *  reads. */
  stackingRuleSettings?: RuleSettings | null;
  /** Report templates saved under a name (F3.2). Optional so that a snapshot
   *  written before they existed still reads. */
  reportTemplates?: ReportTemplate[];
  /** Parameter studies (F4.1, F4.2): their definitions. Optional so that a
   *  snapshot written before they existed still reads. */
  studies?: StudyDef[];
  /** Sandwiches that could not be read, carried through untouched. */
  unsupportedSandwiches?: unknown[];
  /** Analyses of the project as a whole, by kind (see store/analyses). */
  analyses?: Record<string, AnalysisEntry[]>;
  /** What could not be used when the file was read. Empty on the way out. */
  importNotices?: ImportNotice[];
}

/** A comparison column from the file, as a laminate id and load-case id of
 *  this session - or null when the file no longer has it.
 *
 *  Load cases get fresh ids on every open, so the file names one by position
 *  and name. The position is tried first; if the name there differs, the
 *  file was edited in eLamX 3.x and the name is searched instead, as long as
 *  it is unambiguous. */
function resolveVariant(
  variant: ComparisonVariant,
  laminates: LaminateConfig[],
  snapshots: Snapshot[],
): Variant | null {
  if (variant.snapshot_id) {
    const id = variant.snapshot_id;
    return snapshots.some((s) => s.id === id) ? { laminateId: "", loadCaseId: "", snapshotId: id } : null;
  }
  const laminate = laminates.find((l) => l.id === variant.laminate_uuid);
  if (!laminate) return null;
  if (laminate.loadCases.length === 0) return { laminateId: laminate.id, loadCaseId: unsavedLoadCaseId(laminate.id) };
  const atIndex = laminate.loadCases[variant.load_case_index];
  if (atIndex && atIndex.name === variant.load_case_name) {
    return { laminateId: laminate.id, loadCaseId: atIndex.id };
  }
  const byName = laminate.loadCases.filter((c) => c.name === variant.load_case_name);
  return byName.length === 1 ? { laminateId: laminate.id, loadCaseId: byName[0].id } : null;
}

/** The reverse: a column of this session as the file names it, or null when
 *  it points at something that no longer exists. */
function toFileVariant(variant: Variant, laminates: LaminateConfig[], snapshots: Snapshot[]): ComparisonVariant | null {
  if (variant.snapshotId) {
    const id = variant.snapshotId;
    return snapshots.some((s) => s.id === id)
      ? { laminate_uuid: "", load_case_index: 0, load_case_name: "", snapshot_id: id }
      : null;
  }
  const laminate = laminates.find((l) => l.id === variant.laminateId);
  if (laminate?.loadCases.length === 0) return { laminate_uuid: laminate.id, load_case_index: 0, load_case_name: "" };
  const index = laminate?.loadCases.findIndex((c) => c.id === variant.loadCaseId) ?? -1;
  if (!laminate || index < 0) return null;
  return {
    laminate_uuid: laminate.id,
    load_case_index: index,
    load_case_name: laminate.loadCases[index].name,
  };
}

/** The extension to write, or null when there is nothing in it - the core
 *  writes no element then, so a project using no web-only feature stays
 *  exactly what the desktop would write. */
function toWebExtension(snapshot: ProjectSnapshot): WebExtension | null {
  const snapshots = snapshot.snapshots ?? [];
  const variants = (snapshot.comparison ?? [])
    .map((v) => toFileVariant(v, snapshot.laminates, snapshots))
    .filter((v): v is ComparisonVariant => v !== null);
  const extension: WebExtension = {
    schema: 1,
    // Written by the core from the layers themselves.
    layer_criteria: [],
    studies: (snapshot.studies ?? []).map((s) => toFileStudy(s, snapshot.laminates)),
    snapshots,
    report_templates: (snapshot.reportTemplates ?? []).map(toFileTemplate),
    comparison: variants.length > 0 ? { variants } : null,
    stacking_rule_settings: snapshot.stackingRuleSettings ?? null,
    drapings: (writeListed("project", snapshot.analyses).drapings ?? []) as SavedDraping[],
  };
  const empty =
    extension.layer_criteria.length === 0 &&
    extension.studies.length === 0 &&
    extension.snapshots.length === 0 &&
    extension.report_templates.length === 0 &&
    extension.comparison === null &&
    extension.stacking_rule_settings === null &&
    extension.drapings.length === 0;
  return empty ? null : extension;
}

const KNOWN_CRITERIA = new Set<string>(CRITERIA.map((c) => c.id));

function asCriterionId(value: string | null): CriterionId {
  // The core rejects criteria it cannot resolve, so anything arriving here is
  // one it knows. It may still be one this build's UI has no entry for, in
  // which case falling back keeps the file open instead of failing on a
  // dropdown value.
  return value && KNOWN_CRITERIA.has(value) ? (value as CriterionId) : DEFAULT_CRITERION_ID;
}

/** A layer's criteria as the row keeps them: what says nothing is absent, so a layer from eLamX 3.x looks exactly as it did before extra
 *  criteria existed. The core has already dropped ids it does not know. */
function criteriaRowOf(l: LayerDto): Pick<LayerRow, "criterionId" | "extraCriteria" | "criterionLevel" | "extraLevels"> {
  const extra = (l.extra_criteria ?? [])
    .map((id, i) => ({ id, level: l.extra_levels?.[i] ?? 1 }))
    .filter((c): c is CriterionCheck => KNOWN_CRITERIA.has(c.id));
  return withChecks({ criterionId: DEFAULT_CRITERION_ID }, [{ id: asCriterionId(l.criterion_id), level: l.criterion_level ?? 1 }, ...extra]);
}

/** Which of the two input formats a file is.
 *
 *  `reduced` is `.elamxb`, the shorthand the batch mode takes: the same root
 *  element, a different document. Chosen by the caller from the file name
 *  rather than sniffed, which is how the original decides too - its batch mode
 *  has a `--reducedinput` switch. */
export type ProjectFormat = "project" | "reduced";

/** Parses `.elamx` (or `.elamxb`) XML into the app's state. Throws with the
 *  core's own message (which names the offending element) if the file cannot be
 *  read. */
export async function importProject(
  xml: string,
  format: ProjectFormat = "project",
): Promise<ProjectSnapshot> {
  const project: ProjectDto = JSON.parse(
    format === "reduced" ? await elamx.import_elamxb(xml) : await elamx.import_elamx(xml),
  );

  const bucklings: Record<string, BucklingInputDto> = {};
  const lastPlyFailures: Record<string, LastPlyFailureInputDto> = {};
  const pressureVessels: Record<string, PressureVesselInputDto> = {};
  const deformations: Record<string, DeformationInputDto> = {};
  const vibrations: Record<string, VibrationInputDto> = {};
  const springIns: Record<string, SpringInInputDto> = {};
  const cutouts: Record<string, CutoutInputDto> = {};
  const [optimization, ...extraOptimizations] = project.optimizations ?? [];
  const laminates = project.laminates.map((entry) => {
    const dto = entry.laminate;
    const [buckling, ...extraBucklings] = entry.bucklings;
    const [lastPlyFailure, ...extraLastPlyFailures] = entry.last_ply_failures ?? [];
    const [pressureVessel, ...extraPressureVessels] = entry.pressure_vessels ?? [];
    const [deformation, ...extraDeformations] = entry.deformations ?? [];
    const [vibration, ...extraVibrations] = entry.vibrations ?? [];
    const [springIn, ...extraSpringIns] = entry.spring_ins ?? [];
    const [cutout, ...extraCutouts] = entry.cutouts ?? [];

    // Every <calculation> becomes a load case, in file order. A laminate with
    // none keeps none (see loadCasesOf).
    const loadCases: LoadCase[] = entry.calculations.map((calculation, i) => ({
      id: crypto.randomUUID(),
      name: calculation.name || `${i + 1}`,
      dofValues: calculation.use_strain.map((useStrain, k) =>
        useStrain ? calculation.strains[STRAIN_FIELDS[k]] : calculation.loads[LOAD_FIELDS[k]],
      ),
      useStrain: [...calculation.use_strain],
      deltaT: calculation.loads.delta_t ?? 0,
      deltaH: calculation.loads.delta_h ?? 0,
      ...(calculation.keep_hygrothermal_constant ? { keepHygrothermalConstant: true } : {}),
      ...(calculation.transverse ? { transverse: calculation.transverse } : {}),
      ...(calculation.unknown ? { unknown: calculation.unknown } : {}),
    }));

    const config: LaminateConfig = {
      ...defaultLaminateConfig(dto.id, dto.name, ""),
      layers: dto.layers.map(
        (l): LayerRow => ({
          id: l.id,
          name: l.name,
          angle: l.angle,
          thickness: l.thickness,
          materialId: l.material_id,
          ...criteriaRowOf(l),
        }),
      ),
      symmetric: dto.symmetric,
      withMiddleLayer: dto.with_middle_layer,
      invertZ: dto.invert_z,
      offset: dto.offset,
      // A file's load case may prescribe strains for some degrees of freedom
      // and loads for the others, so the stored value per DOF comes from
      // whichever of the two that flag selects (see loadCases above).
      loadCases,
      carryOver: {
        bucklingName: givenName(buckling?.name, UNNAMED.buckling),
        lastPlyFailureName: givenName(lastPlyFailure?.name, UNNAMED.lastPlyFailure),
        pressureVesselName: givenName(pressureVessel?.name, UNNAMED.pressureVessel),
        deformationName: givenName(deformation?.name, UNNAMED.deformation),
        vibrationName: givenName(vibration?.name, UNNAMED.vibration),
        springInName: givenName(springIn?.name, UNNAMED.springIn),
        cutoutName: givenName(cutout?.name, UNNAMED.cutout),
        bucklingUnknown: buckling?.unknown,
        lastPlyFailureUnknown: lastPlyFailure?.unknown,
        pressureVesselUnknown: pressureVessel?.unknown,
        deformationUnknown: deformation?.unknown,
        vibrationUnknown: vibration?.unknown,
        springInUnknown: springIn?.unknown,
        cutoutUnknown: cutout?.unknown,
        extraVibrations,
        extraSpringIns,
        extraCutouts,
        extraBucklings,
        extraLastPlyFailures,
        extraPressureVessels,
        extraDeformations,
        unsupportedModules: entry.unsupported_modules ?? [],
      },
      analyses: readListed("laminate", entry),
    };

    if (buckling) bucklings[dto.id] = buckling.input;
    if (lastPlyFailure) lastPlyFailures[dto.id] = lastPlyFailure.input;
    if (pressureVessel) pressureVessels[dto.id] = pressureVessel.input;
    if (deformation) deformations[dto.id] = deformation.input;
    if (vibration) vibrations[dto.id] = vibration.input;
    if (springIn) springIns[dto.id] = springIn.input;
    if (cutout) cutouts[dto.id] = cutout.input;
    return config;
  });

  const extension = project.web_extension ?? null;
  const importNotices: ImportNotice[] = [...(project.import_notices ?? [])];
  const comparison: Variant[] = [];
  const snapshots = (extension?.snapshots ?? []).map(withoutUnknownReserve);
  for (const variant of extension?.comparison?.variants ?? []) {
    const resolved = resolveVariant(variant, laminates, snapshots);
    if (resolved) {
      comparison.push(resolved);
    } else {
      importNotices.push({
        kind: "comparison_variant_dropped",
        laminate:
          variant.snapshot_id ??
          laminates.find((l) => l.id === variant.laminate_uuid)?.name ??
          variant.laminate_uuid,
        loadCase: variant.load_case_name,
      });
    }
  }

  const dropped: DroppedStudyRef[] = [];
  const studies = (extension?.studies ?? []).map((s) => fromFileStudy(s, laminates, dropped));
  for (const d of dropped) importNotices.push({ kind: "study_load_case_dropped", study: d.study, loadCase: d.loadCase });

  return {
    materials: project.materials,
    fibres: project.fibres ?? [],
    matrices: project.matrices ?? [],
    laminates,
    bucklings,
    lastPlyFailures,
    pressureVessels,
    deformations,
    vibrations,
    springIns,
    cutouts,
    optimization,
    extraOptimizations,
    version: project.version,
    unsupportedSections: project.unsupported_sections ?? [],
    unknown: project.unknown ?? {},
    comparison,
    snapshots,
    studies,
    reportTemplates: (extension?.report_templates ?? []).map(fromFileTemplate),
    stackingRuleSettings: extension?.stacking_rule_settings ?? null,
    unsupportedSandwiches: project.unsupported_sandwiches ?? [],
    importNotices,
    analyses: readListed("project", { ...project, drapings: extension?.drapings }),
  };
}

/** Whether reading failed because the file is of a later version: then it is not
 *  damaged, and must not be called so. The core's words, before translation. */
export const isNewerFile = (e: unknown): boolean => /^das Dateiformat \d+ ist neuer/.test(e instanceof Error ? e.message : String(e));

/** Whether an exported file is of the format eLamX before 3.4 does not open. */
export const needsNewerElamx = (xml: string): boolean => /^(?:<\?xml[^>]*>\s*)?<elamx version="2"/.test(xml);

/** Serialises the app's state to `.elamx` XML. */
export async function exportProject(snapshot: ProjectSnapshot): Promise<string> {

  const project: ProjectDto = {
    ...writeListed("project", snapshot.analyses),
    version: snapshot.version || "1",
    unsupported_sections: snapshot.unsupportedSections,
    unknown: snapshot.unknown ?? {},
    unsupported_sandwiches: snapshot.unsupportedSandwiches ?? [],
    web_extension: toWebExtension(snapshot),
    materials: snapshot.materials,
    fibres: snapshot.fibres,
    matrices: snapshot.matrices,
    optimizations: [
      ...(snapshot.optimization ? [snapshot.optimization] : []),
      ...((snapshot.extraOptimizations ?? []) as OptimizationEntryDto[]),
    ],
    laminates: snapshot.laminates.map((config) => {
      const carry = config.carryOver ?? {};

      const calculations: CalculationDto[] = config.loadCases.map((loadCase) => {
        const loads: Record<string, number> = {
          n_x: 0, n_y: 0, n_xy: 0, m_x: 0, m_y: 0, m_xy: 0,
          delta_t: loadCase.deltaT, delta_h: loadCase.deltaH,
          nt_x: 0, nt_y: 0, nt_xy: 0, mt_x: 0, mt_y: 0, mt_xy: 0,
        };
        const strains: Record<string, number> = {
          epsilon_x: 0, epsilon_y: 0, gamma_xy: 0, kappa_x: 0, kappa_y: 0, kappa_xy: 0,
        };
        loadCase.dofValues.forEach((value, i) => {
          if (loadCase.useStrain[i]) strains[STRAIN_FIELDS[i]] = value;
          else loads[LOAD_FIELDS[i]] = value;
        });
        return {
          name: loadCase.name,
          loads,
          strains,
          use_strain: [...loadCase.useStrain],
          keep_hygrothermal_constant: loadCase.keepHygrothermalConstant ?? false,
          ...(loadCase.transverse ? { transverse: loadCase.transverse } : {}),
          unknown: loadCase.unknown,
        };
      });

      const buckling = snapshot.bucklings[config.id];
      const lastPlyFailure = snapshot.lastPlyFailures[config.id];
      const pressureVessel = snapshot.pressureVessels[config.id];
      const deformation = snapshot.deformations[config.id];
      const vibration = snapshot.vibrations[config.id];
      const springIn = snapshot.springIns[config.id];
      const cutout = snapshot.cutouts[config.id];

      return {
        ...writeListed("laminate", config.analyses),
        laminate: {
          id: config.id,
          name: config.name,
          layers: config.layers.map((l) => ({
            id: l.id,
            name: l.name,
            angle: l.angle,
            thickness: l.thickness,
            material_id: l.materialId,
            criterion_id: l.criterionId,
            extra_criteria: l.extraCriteria ?? [],
            ...levelsDto(l),
          })),
          symmetric: config.symmetric,
          with_middle_layer: config.withMiddleLayer,
          invert_z: config.invertZ,
          offset: config.offset,
        },
        calculations,
        bucklings: [
          ...(buckling
            ? [{ name: carry.bucklingName ?? UNNAMED.buckling, input: buckling, unknown: carry.bucklingUnknown }]
            : []),
          ...((carry.extraBucklings ?? []) as BucklingEntryDto[]),
        ],
        last_ply_failures: [
          ...(lastPlyFailure
            ? [{ name: carry.lastPlyFailureName ?? UNNAMED.lastPlyFailure, input: lastPlyFailure, unknown: carry.lastPlyFailureUnknown }]
            : []),
          ...((carry.extraLastPlyFailures ?? []) as LastPlyFailureEntryDto[]),
        ],
        pressure_vessels: [
          ...(pressureVessel
            ? [{ name: carry.pressureVesselName ?? UNNAMED.pressureVessel, input: pressureVessel, unknown: carry.pressureVesselUnknown }]
            : []),
          ...((carry.extraPressureVessels ?? []) as PressureVesselEntryDto[]),
        ],
        deformations: [
          ...(deformation
            ? [{ name: carry.deformationName ?? UNNAMED.deformation, input: deformation, unknown: carry.deformationUnknown }]
            : []),
          ...((carry.extraDeformations ?? []) as DeformationEntryDto[]),
        ],
        vibrations: [
          ...(vibration
            ? [{ name: carry.vibrationName ?? UNNAMED.vibration, input: vibration, unknown: carry.vibrationUnknown }]
            : []),
          ...((carry.extraVibrations ?? []) as VibrationEntryDto[]),
        ],
        spring_ins: [
          ...(springIn ? [{ name: carry.springInName ?? UNNAMED.springIn, input: springIn, unknown: carry.springInUnknown }] : []),
          ...((carry.extraSpringIns ?? []) as SpringInEntryDto[]),
        ],
        cutouts: [
          ...(cutout ? [{ name: carry.cutoutName ?? UNNAMED.cutout, input: cutout, unknown: carry.cutoutUnknown }] : []),
          ...((carry.extraCutouts ?? []) as CutoutEntryDto[]),
        ],
        unsupported_modules: carry.unsupportedModules ?? [],
      };
    }),
  };

  return await elamx.export_elamx(JSON.stringify(project));
}

/** Hands the XML to the browser as a download. */
export function downloadProject(xml: string, filename: string) {
  const blob = new Blob([xml], { type: "application/xml" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename.endsWith(".elamx") ? filename : `${filename}.elamx`;
  document.body.appendChild(link);
  link.click();
  link.remove();
  // Revoking immediately can cancel the download in some browsers; one turn of
  // the event loop is enough for the click to have been handled.
  setTimeout(() => URL.revokeObjectURL(url), 0);
}
