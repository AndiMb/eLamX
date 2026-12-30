// The results a report shows, computed for the report.
//
// Not read from the atoms the pages use: those hold what is open, for the
// active load case, and a module nobody opened has computed nothing. The
// report asks the core directly (`elamx`, the same worker the pages use) for
// every laminate and load case it covers and for every module the laminate is
// configured for, so it is complete whatever the screen shows.

import { parseReserves } from "../reserve";
import type { InterlaminarResult } from "../generated/InterlaminarResult";
import type { StrengthResult } from "../generated/StrengthResult";
import { withMiddles } from "../plyMiddles";
import { strengthCase } from "../../store/detailAtoms";
import type { TransverseForces } from "../generated/TransverseForces";
import { strengthVerdict, type StrengthVerdict } from "../strengthVerdict";
import type {
  AngleSweepResponse,
  BucklingInputDto,
  BucklingResponse,
  CltResponse,
  DeformationInputDto,
  DeformationResponse,
  FailureEnvelopeResponse,
  LastPlyFailureInputDto,
  LastPlyFailureResponse,
  MaterialDto,
  PlateFieldResponse,
  VibrationInputDto,
  VibrationResponse,
} from "../types";
import type { ProjectSnapshot } from "../projectFile";
import { loadCasesOf, type LaminateConfig, type LoadCase } from "../../store/laminateAtoms";
import { buildCltRequest, laminateDtoOf } from "../../store/derivedAtoms";
import type { ReportTemplate, SectionKind } from "./model";
import { hasTests, isProof, solveProofs, solveTests, type Proof, type TestSeries } from "./proofs";
import type { WasmEntryPoint } from "../wasm.worker";
import type { ModuleType } from "../moduleRegistry";
import { CARRIED, CARRIED_KINDS, type AnalysisEntry, type CarriedKind } from "../../store/analysisAtoms";
import { snapshotCltRequest } from "../compare/snapshot";
import type { StudyDef } from "../study/model";
import type { StudyPlan } from "../study/plan";
import type { PointResult } from "../study/evaluate";
import type { CollectedStudy } from "./sections/studies";
import { criticalLayerIndex, governingSurface } from "../failureMetric";
import { withKnownReserves } from "../knownReserves";
import { lpfMissingStrengths, parseLastPlyFailure } from "../lpfVerdict";
import { SURFACE_SAMPLES } from "../../store/bucklingAtoms";
import { PLATE_SAMPLES } from "../../store/plateViewAtoms";
import { ENVELOPE_QUALITY } from "../../store/failureBodyAtoms";

/** The part of the core the report calls - `elamx` in the app, the same in
 *  a test. */
export interface ReportCompute {
  compute_clt(request: string): Promise<string>;
  compute_interlaminar_shear(request: string): Promise<string>;
  compute_strength(request: string): Promise<string>;
  compute_angle_sweep(request: string, deltaAngleDeg: number): Promise<string>;
  compute_buckling(request: string): Promise<string>;
  compute_vibration(request: string): Promise<string>;
  compute_deformation(request: string): Promise<string>;
  compute_last_ply_failure(request: string): Promise<string>;
  compute_buckling_surface(request: string): Promise<string>;
  compute_vibration_surface(request: string): Promise<string>;
  compute_deformation_field(request: string): Promise<string>;
  compute_failure_envelope(request: string): Promise<string>;
  compute_raw(method: WasmEntryPoint, request: string): Promise<string>;
}

/** A module's input and its result - or why there is none. */
export type ModuleOutcome<I, R> = { input: I; result: R } | { input: I; error: string };

export interface LoadCaseResults {
  loadCase: LoadCase;
  /** Whether it is the one the laminate shows. */
  active: boolean;
  clt: CltResponse | null;
  error?: string;
  /** Names of the materials without a strength their criteria need; the plies'
   *  reserves are "not a number" there. */
  missingStrengths?: string[];
  /** What may be said about strength under this load case. */
  verdict?: StrengthVerdict;
  /** Whether the middles of the plies were asked for and could be calculated;
   *  then they are in `clt`. */
  middles?: { checked: true } | { error: string };
  /** The shear between the plies, where the load case has transverse forces. */
  shear?: ModuleOutcome<TransverseForces, InterlaminarResult>;
  /** The failure body of the governing ply under this load case, for its
   *  figure; null when there is none or it could not be computed. */
  failureBody?: CriticalFailureBody | null;
}

export interface CriticalFailureBody {
  /** Index of the governing ply in the expanded stack. */
  index: number;
  criterion: string;
  materialName: string;
  envelope: FailureEnvelopeResponse;
}

export interface LaminateResults {
  config: LaminateConfig;
  /** The first load case's response - the stack's own properties, which do
   *  not depend on the load. */
  base: CltResponse | null;
  cases: LoadCaseResults[];
  sweep: AngleSweepResponse | null;
  /** `missing` names the materials without the strengths the analysis needs. */
  lastPlyFailure: (Named & { outcome: ModuleOutcome<LastPlyFailureInputDto, LastPlyFailureResponse>; missing: string[] })[];
  /** `shape` is the first mode, or the deflection, for the figure; null where
   *  it could not be computed. */
  buckling: (Named & { outcome: ModuleOutcome<BucklingInputDto, BucklingResponse>; shape: number[][] | null })[];
  vibration: (Named & { outcome: ModuleOutcome<VibrationInputDto, VibrationResponse>; shape: number[][] | null })[];
  deformation: (Named & { outcome: ModuleOutcome<DeformationInputDto, DeformationResponse>; shape: PlateFieldResponse | null })[];
  /** The joints, profiles, holes, vessels and corners. */
  proofs: Proof[];
  /** The laminate's calculations that are not in this report. */
  notCovered: CalculationOf[];
}

/** One of several calculations of a kind; the name tells them apart and is
 *  empty for the only one. */
interface Named {
  name: string;
}

/** A calculation of a laminate as the report lists it. */
export interface CalculationOf {
  kind: ModuleType;
  /** As stored: empty for one that was never named. */
  name: string;
  input: unknown;
  /** Names it for `CollectOptions.without`. */
  key: string;
}

const FIRST_INPUT = {
  lastPlyFailure: "lastPlyFailures",
  buckling: "bucklings",
  deformation: "deformations",
  vibration: "vibrations",
  cutout: "cutouts",
  pressureVessel: "pressureVessels",
  springIn: "springIns",
} as const satisfies Record<CarriedKind, keyof ProjectSnapshot>;

export const REPORTED_KINDS = ["lastPlyFailure", "buckling", "vibration", "deformation"] as const satisfies readonly ModuleType[];

/** A laminate's calculations of one kind, or all of them, as the tree has
 *  them. */
export function calculationsOf(project: ReportProject, config: LaminateConfig, only?: ModuleType): CalculationOf[] {
  const carry = config.carryOver ?? {};
  const carried = CARRIED_KINDS.map((kind): [ModuleType, AnalysisEntry[]] => {
    const first = project[FIRST_INPUT[kind]]?.[config.id];
    const extras = (carry[CARRIED[kind].extras] ?? []) as AnalysisEntry[];
    return [kind, first ? [{ name: carry[CARRIED[kind].name] ?? "", input: first }, ...extras] : extras];
  });
  const listed = Object.entries(config.analyses ?? {}) as [ModuleType, AnalysisEntry[]][];
  return [...carried, ...listed]
    .filter(([kind]) => !only || kind === only)
    .flatMap(([kind, entries]) => entries.map(({ name, input }, i) => ({ kind, name, input, key: `${config.id}|${kind}|${i}` })));
}

/** The calculations of a laminate that a report with these parts shows. */
export function reportedCalculations(project: ReportProject, config: LaminateConfig, sections: readonly SectionKind[]): CalculationOf[] {
  return calculationsOf(project, config).filter(
    (c) =>
      REPORTED_KINDS.some((kind) => kind === c.kind && sections.includes(kind === "lastPlyFailure" ? "failureSequence" : kind)) ||
      (sections.includes("proofs") && isProof(c)),
  );
}

export const loadCaseKey = (laminateId: string, loadCaseId: string) => `${laminateId}|clt|${loadCaseId}`;

export interface ComparisonColumn {
  laminateName: string;
  loadCaseName: string;
  clt: CltResponse | null;
  /** Names of the materials without a strength their criteria need. */
  missingStrengths?: string[];
}

export interface CollectedResults {
  materials: MaterialDto[];
  laminates: LaminateResults[];
  comparison: ComparisonColumn[];
  /** The project's studies, with their results. Empty unless the template
   *  asks for them. */
  studies: CollectedStudy[];
  /** The project's series of tests. */
  tests: TestSeries[];
  /** The project's own calculations that are not in this report. */
  notCovered: Pick<CalculationOf, "kind" | "name">[];
}

/** How the report gets a study's results: its plan against the project, and
 *  the points computed - on the batch worker in the app, or taken from the
 *  study page when that holds a finished run of these very inputs. */
export interface StudyRunner {
  plan(study: StudyDef): StudyPlan;
  run(study: StudyDef, plan: StudyPlan): Promise<(PointResult | undefined)[]>;
}

/** What a report needs of the project: the file's view of it. */
export type ReportProject = Pick<
  ProjectSnapshot,
  "materials" | "laminates" | "bucklings" | "vibrations" | "deformations" | "lastPlyFailures" | "comparison" | "studies" | "snapshots"
> &
  Partial<Pick<ProjectSnapshot, "cutouts" | "pressureVessels" | "springIns" | "analyses">>;

function message(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

async function run<I, R>(
  input: I,
  call: (request: string) => Promise<string>,
  request: object,
  parse: (json: string) => R = parseReserves<R>,
): Promise<ModuleOutcome<I, R>> {
  try {
    return { input, result: parse(await call(JSON.stringify({ ...request, input }))) };
  } catch (error) {
    return { input, error: message(error) };
  }
}

/** A second call for a picture's data. A picture that cannot be had is left
 *  out; it does not take the numbers it would illustrate with it. */
async function optional<T>(call: () => Promise<string>): Promise<T | null> {
  try {
    return JSON.parse(await call()) as T;
  } catch {
    return null;
  }
}

// What the plate figures draw, sampled on the grids the modules sample on: the
// lowest positive buckling mode, as the module lists them, the first natural
// mode and the deflection.

async function bucklingShape(outcome: ModuleOutcome<BucklingInputDto, BucklingResponse>, compute: ReportCompute) {
  const mode = "result" in outcome ? outcome.result.modes.find((m) => m.eigenvalue >= 0 && Number.isFinite(m.eigenvalue)) : undefined;
  if (!mode) return null;
  const request = { input: outcome.input, shape: mode.shape, samples: SURFACE_SAMPLES };
  return optional<number[][]>(() => compute.compute_buckling_surface(JSON.stringify(request)));
}

async function vibrationShape(outcome: ModuleOutcome<VibrationInputDto, VibrationResponse>, compute: ReportCompute) {
  const mode = "result" in outcome ? outcome.result.modes[0] : undefined;
  if (!mode) return null;
  const request = { input: outcome.input, shape: mode.shape, samples: SURFACE_SAMPLES };
  return optional<number[][]>(() => compute.compute_vibration_surface(JSON.stringify(request)));
}

async function deflectionField(
  plate: object,
  outcome: ModuleOutcome<DeformationInputDto, DeformationResponse>,
  compute: ReportCompute,
) {
  if (!("result" in outcome)) return null;
  const request = {
    ...plate,
    input: outcome.input,
    coefficients: outcome.result.coefficients,
    field: "Deflection",
    layer: 0,
    position: "Upper",
    samples: PLATE_SAMPLES,
  };
  return optional<PlateFieldResponse>(() => compute.compute_deformation_field(JSON.stringify(request)));
}

/** A ply calculation, its reserves unknown where the strengths are missing. */
async function solvePlies(
  compute: ReportCompute,
  request: object,
  materials: Record<string, MaterialDto>,
  middles: StrengthResult["layers"] = [],
): Promise<{ clt: CltResponse; missingStrengths: string[] }> {
  const solved = parseReserves<CltResponse>(await compute.compute_clt(JSON.stringify(request)));
  const { clt, missing } = withKnownReserves({ ...solved, layer_results: withMiddles(solved.layer_results, middles) }, materials);
  return { clt, missingStrengths: namesOf(missing, materials) };
}

function namesOf(ids: readonly string[], materials: Record<string, MaterialDto>): string[] {
  return ids.map((id) => materials[id]?.name ?? "?");
}

/** The governing ply's failure body under one load case, for the criterion
 *  that governs it - which need not be the ply's first. Bodies depend only on
 *  material and criterion, so load cases share them through `envelopes`. */
async function criticalBody(
  clt: CltResponse,
  materials: Record<string, MaterialDto>,
  compute: ReportCompute,
  envelopes: Map<string, Promise<FailureEnvelopeResponse | null>>,
): Promise<CriticalFailureBody | null> {
  const index = criticalLayerIndex(clt.layer_results);
  if (index < 0) return null;
  const ply = clt.layer_contributions[index];
  const material = ply ? materials[ply.material_id] : undefined;
  if (!material) return null;
  const criterion = governingSurface(clt.layer_results[index]).criterion;
  const key = `${material.id}|${criterion}`;
  let envelope = envelopes.get(key);
  if (!envelope) {
    const request = { material, criterion_id: criterion, quality: ENVELOPE_QUALITY };
    envelope = optional<FailureEnvelopeResponse>(() => compute.compute_failure_envelope(JSON.stringify(request)));
    envelopes.set(key, envelope);
  }
  const body = await envelope;
  return body ? { index, criterion, materialName: material.name, envelope: body } : null;
}

/** The laminates a template covers, in the project's order. */
export function laminatesOf(template: ReportTemplate, project: ReportProject): LaminateConfig[] {
  return template.laminates.length === 0
    ? project.laminates
    : project.laminates.filter((l) => template.laminates.includes(l.id));
}

export interface CollectOptions {
  /** Called after each laminate. */
  onProgress?: (done: number, total: number) => void;
  studies?: StudyRunner;
  /** The one load the comparison's columns share, if they do. */
  comparisonLoad?: LoadCase | null;
  /** Whether the page of a laminate counts the middles of its plies. */
  middles?: (laminateId: string) => boolean;
  /** Keys (`calculationsOf`, `loadCaseKey`) of what was ticked off. */
  without?: readonly string[];
}

/**
 * Computes everything the template asks for. `activeLoadCase` names each
 * laminate's active case, for a template that covers only those.
 */
export async function collectResults(
  template: ReportTemplate,
  project: ReportProject,
  compute: ReportCompute,
  activeLoadCase: (laminateId: string) => string | undefined,
  { onProgress, studies: studyRunner, comparisonLoad, middles, without: left = [] }: CollectOptions = {},
): Promise<CollectedResults> {
  const without = new Set(left);
  const materials = Object.fromEntries(project.materials.map((m) => [m.id, m]));
  const wants = (kind: ReportTemplate["sections"][number]) => template.sections.includes(kind);
  const configs = laminatesOf(template, project);
  const laminates: LaminateResults[] = [];

  for (const [index, config] of configs.entries()) {
    const laminate = laminateDtoOf(config);
    const all = loadCasesOf(config);
    const activeId = activeLoadCase(config.id) ?? all[0].id;
    const chosen = template.loadCases === "all" ? all : all.filter((c) => c.id === activeId).slice(0, 1);
    const kept = (chosen.length > 0 ? chosen : all.slice(0, 1)).filter((c) => !without.has(loadCaseKey(config.id, c.id)));
    const cases: LoadCaseResults[] = [];
    const envelopes = new Map<string, Promise<FailureEnvelopeResponse | null>>();
    for (const loadCase of kept) {
      try {
        const request = buildCltRequest(laminate, materials, loadCase);
        const middle = middles?.(config.id)
          ? await run<object, StrengthResult>(strengthCase({ laminate, materials }, loadCase), compute.compute_strength, { laminate, materials })
          : undefined;
        const { clt, missingStrengths } = await solvePlies(compute, request, materials, middle && "result" in middle ? middle.result.layers : []);
        const failureBody = wants("layerResults") ? await criticalBody(clt, materials, compute, envelopes) : undefined;
        const verdict = strengthVerdict(clt.layer_results, clt.layer_contributions, materials);
        const shear = loadCase.transverse
          ? await run<TransverseForces, InterlaminarResult>(loadCase.transverse, compute.compute_interlaminar_shear, { laminate, materials })
          : undefined;
        cases.push({ loadCase, active: loadCase.id === activeId, clt, missingStrengths, verdict, shear, failureBody, middles: middle && ("error" in middle ? { error: middle.error } : { checked: true }) });
      } catch (error) {
        cases.push({ loadCase, active: loadCase.id === activeId, clt: null, error: message(error) });
      }
    }
    let sweep: AngleSweepResponse | null = null;
    if (wants("abd")) {
      try {
        sweep = JSON.parse(
          await compute.compute_angle_sweep(JSON.stringify({ laminate, materials }), 5),
        ) as AngleSweepResponse;
      } catch {
        sweep = null;
      }
    }
    const plate = { laminate, materials };
    const shown = new Set(reportedCalculations(project, config, template.sections).map((c) => c.key));
    const base = cases.find((c) => c.clt)?.clt ?? null;
    const calculations = calculationsOf(project, config).filter((c) => !without.has(c.key));
    /** The laminate's plies, also where no load case is in the report. */
    const plies = async () => {
      if (base || !calculations.some((c) => c.kind === "pressureVessel")) return base?.layer_contributions ?? [];
      const solved = await solvePlies(compute, buildCltRequest(laminate, materials, all[0]), materials).catch(() => null);
      return solved?.clt.layer_contributions ?? [];
    };
    /** Those of one kind that the template wants, one after the other. */
    const each = async <T>(kind: (typeof REPORTED_KINDS)[number], section: SectionKind, solve: (input: never) => Promise<T>) => {
      const solved: (T & Named)[] = [];
      const own = wants(section) ? calculations.filter((c) => c.kind === kind) : [];
      for (const { name, input, key } of own) {
        solved.push({ name: own.length > 1 ? name || `${own.findIndex((c) => c.key === key) + 1}` : "", ...(await solve(input as never)) });
      }
      return solved;
    };
    laminates.push({
      config,
      base,
      cases,
      sweep,
      lastPlyFailure: await each("lastPlyFailure", "failureSequence", async (input: LastPlyFailureInputDto) => {
        const outcome = await run<LastPlyFailureInputDto, LastPlyFailureResponse>(
          input,
          compute.compute_last_ply_failure,
          plate,
          parseLastPlyFailure,
        );
        const lacking =
          "result" in outcome ? lpfMissingStrengths(outcome.result.iterations, base?.layer_contributions ?? [], materials) : [];
        return { outcome, missing: namesOf(lacking, materials) };
      }),
      buckling: await each("buckling", "buckling", async (input: BucklingInputDto) => {
        const outcome = await run<BucklingInputDto, BucklingResponse>(input, compute.compute_buckling, plate);
        return { outcome, shape: await bucklingShape(outcome, compute) };
      }),
      vibration: await each("vibration", "vibration", async (input: VibrationInputDto) => {
        const outcome = await run<VibrationInputDto, VibrationResponse>(input, compute.compute_vibration, plate);
        return { outcome, shape: await vibrationShape(outcome, compute) };
      }),
      deformation: await each("deformation", "deformation", async (input: DeformationInputDto) => {
        const outcome = await run<DeformationInputDto, DeformationResponse>(input, compute.compute_deformation, plate);
        return { outcome, shape: await deflectionField(plate, outcome, compute) };
      }),
      proofs: wants("proofs") ? await solveProofs(calculations, config, project.laminates, materials, compute.compute_raw, await plies()) : [],
      // One that is left out is named: nobody should take it for made.
      notCovered: calculationsOf(project, config).filter((c) => !shown.has(c.key) || without.has(c.key)),
    });
    onProgress?.(index + 1, configs.length);
  }

  const comparison: ComparisonColumn[] = [];
  if (wants("comparison")) {
    for (const variant of project.comparison ?? []) {
      if (variant.snapshotId) {
        const snapshot = (project.snapshots ?? []).find((s) => s.id === variant.snapshotId);
        if (!snapshot) continue;
        const own = Object.fromEntries(snapshot.materials.map((m) => [m.id, m]));
        const { laminate } = snapshotCltRequest(snapshot);
        const request = comparisonLoad ? buildCltRequest(laminate, own, comparisonLoad) : snapshotCltRequest(snapshot);
        const solved = await solvePlies(compute, request, own).catch(() => ({ clt: null }));
        comparison.push({ laminateName: snapshot.name, loadCaseName: comparisonLoad?.name ?? snapshot.load_case.name, ...solved });
        continue;
      }
      const config = project.laminates.find((l) => l.id === variant.laminateId);
      const loadCase = comparisonLoad ?? (config && loadCasesOf(config).find((c) => c.id === variant.loadCaseId));
      if (!config || !loadCase) continue;
      const request = buildCltRequest(laminateDtoOf(config), materials, loadCase);
      const solved = await solvePlies(compute, request, materials).catch(() => ({ clt: null }));
      comparison.push({ laminateName: config.name, loadCaseName: loadCase.name, ...solved });
    }
  }

  const studies: CollectedStudy[] = [];
  if (wants("studies") && studyRunner) {
    for (const study of project.studies ?? []) {
      const plan = studyRunner.plan(study);
      try {
        studies.push({ study, plan, points: plan.layout ? await studyRunner.run(study, plan) : [], materials: project.materials });
      } catch (error) {
        studies.push({ study, plan, points: [], error: message(error) });
      }
    }
  }

  const tests = wants("testEvaluation") ? await solveTests(project.analyses?.testEvaluation ?? [], compute.compute_raw) : [];

  const notCovered = (Object.entries(project.analyses ?? {}) as [ModuleType, AnalysisEntry[]][]).flatMap(([kind, entries]) => {
    const missing = kind !== "testEvaluation" ? entries : wants(kind) ? [] : entries.filter(hasTests);
    return missing.map(({ name }) => ({ kind, name }));
  });

  // Only the materials the covered laminates use.
  const used = new Set(configs.flatMap((c) => c.layers.map((l) => l.materialId)));
  return { materials: project.materials.filter((m) => used.has(m.id)), laminates, comparison, studies, tests, notCovered };
}
