// The optimisation: state for the search, and the search itself.
//
// Unlike every other module here, this one does NOT run on every keystroke.
// A search is hundreds to thousands of full analyses - the exhaustive one can
// be a million - so it runs when asked and not before. That is the one real
// difference between this module's plumbing and the rest of the app's, and it
// is why the result lives in its own atom rather than being derived from the
// input.
import type { Unknown } from "../lib/generated/Unknown";
import { atom, type WritableAtom } from "jotai";
import { atomWithStorage, createJSONStorage, RESET } from "jotai/utils";
import type {
  ConstraintDto,
  GeneticParametersDto,
  MaterialDto,
  OptimizationInputDto,
  OptimizationProgress,
  OptimizationResponse,
  OptimizerKindId,
} from "../lib/types";
import { BatchCancelled, batchClient, type BatchHandle } from "../lib/batchClient";
import type { Candidate } from "../lib/generated/Candidate";
import type { RuleResult } from "../lib/generated/RuleResult";
import { search, type Ask, type SearchOutcome } from "../lib/optimization/search";
import { setupProblem, type OptimizationSetup } from "../lib/optimization/setup";
import { elamx } from "../lib/wasm";
import { t } from "../i18n";
import { emptyLoads } from "../lib/types";
import { isStored } from "./analysisAtoms";
import { storedPlaceAtom } from "./lastPlace";
import { activeLoadCaseFamily, laminateIdsAtom, loadsOf } from "./laminateAtoms";
import { materialsAtom } from "./materialsAtoms";
import { effectiveRuleSettingsAtom } from "./stackingRuleAtoms";

/**
 * How many laminates a search may calculate before giving up. Only a backstop:
 * the search shows its best stack so far and can be stopped at any time.
 */
export const DEFAULT_BUDGET = 1_000_000_000;

/** eLamX's own starting point: the four standard angles at 0.125 mm. */
export function defaultOptimizationInput(materialId: string): OptimizationInputDto {
  return {
    angles: [0, 45, -45, 90],
    thickness: 0.125,
    material_id: materialId,
    criterion_id: "puck",
    extra_criteria: [],
    constraints: [defaultConstraint("clt")],
    symmetric: false,
    max_layers: 200,
  };
}

/** The core's `GeneticParameters::default`, which is eLamX's own. */
export function defaultGeneticParameters(): GeneticParametersDto {
  return {
    parents: 60,
    children: 60,
    mutation_probability: 0.3,
    shift_probability: 0.2,
    max_generations: 6000,
    stop_after_unchanged: 1000,
    restart_after_unchanged: 400,
    delta_max_layers: 0,
    seed: 1,
  };
}

const json = createJSONStorage<OptimizationSetup>(() => localStorage);

/** Where the search's input is stored, and with it the answer to whether a
 *  search was ever set up at all.
 *
 *  The atom answers with its default either way, so asking it would write an
 *  optimisation into every saved project. The key exists once the module was
 *  edited or a file filled it - which is the real question a save asks. */
export const OPTIMIZATION_STORAGE_KEY = "elamx.optimization";

const storedInputAtom = atomWithStorage<OptimizationSetup>(
  OPTIMIZATION_STORAGE_KEY,
  defaultOptimizationInput(""),
  json,
  { getOnInit: true },
);

type SetupUpdate = OptimizationSetup | typeof RESET | ((previous: OptimizationSetup) => OptimizationSetup);

/** The search as it is set up. Until something is changed it asks for a stack
 *  under the load case last looked at. */
export const optimizationInputAtom: WritableAtom<OptimizationSetup, [SetupUpdate], void> = atom(
  (get): OptimizationSetup => {
    const stored = get(storedInputAtom);
    if (isStored(OPTIMIZATION_STORAGE_KEY)) return stored;
    const ids = get(laminateIdsAtom);
    const last = get(storedPlaceAtom)?.laminateId;
    const id = last && ids.includes(last) ? last : ids[0];
    const loadCase = id === undefined ? null : get(activeLoadCaseFamily(id));
    const loads = loadCase && loadsOf(loadCase);
    if (!loads) return stored;
    const keep = loadCase.keepHygrothermalConstant ? { keep_hygrothermal_constant: true } : {};
    return { ...stored, constraints: [{ kind: "clt", loads, ...keep, ...(loadCase.transverse ? { transverse: loadCase.transverse } : {}) }] };
  },
  (get, set, update: SetupUpdate) =>
    set(storedInputAtom, typeof update === "function" ? update(get(optimizationInputAtom)) : update),
);

export const optimizerAtom = atomWithStorage<OptimizerKindId>(
  "elamx.optimization.optimizer",
  "sequential",
  createJSONStorage<OptimizerKindId>(() => localStorage),
  { getOnInit: true },
);

export const geneticParametersAtom = atomWithStorage<GeneticParametersDto>(
  "elamx.optimization.genetic",
  defaultGeneticParameters(),
  createJSONStorage<GeneticParametersDto>(() => localStorage),
  { getOnInit: true },
);

export interface OptimizationMeta {
  name: string;
  angleType: number;
  /** What the file has on the optimisation and nobody here knows. */
  unknown?: Unknown;
}

/**
 * The two fields of the file's `<optimization>` element the UI never edits.
 *
 * `angleType` is eLamX's memory of which angle preset the wizard offered; this
 * app lets the angles be typed directly and has no preset list, so the number
 * is only kept so that a project saved here still opens on the preset the
 * desktop user picked. `name` is what the desktop shows the module as.
 */
export const optimizationMetaAtom = atomWithStorage<OptimizationMeta>(
  "elamx.optimization.meta",
  // OptimizationModuleData: angleType 0, name from the German bundle.
  { name: "Optimierung", angleType: 0 },
  createJSONStorage<OptimizationMeta>(() => localStorage),
  { getOnInit: true },
);

/** What the last run produced, or the reason it did not. */
export interface OptimizationState {
  /** `cancelled`: stopped by the user; the previous result, if any, stays. */
  status: "idle" | "running" | "done" | "failed" | "cancelled";
  result?: OptimizationResponse;
  /** The question `result` answers, and what is proven about it. */
  outcome?: SearchOutcome;
  /** When the running search was started. */
  since?: number;
  /** How far the running search is, and its best stack so far - with a reserve
   *  against the real loads, whatever loads the core is being asked about. */
  progress?: Partial<OptimizationProgress>;
  error?: string;
  /** The answer is the best a cancelled search had found, not an earlier one. */
  partial?: boolean;
  /** Wall-clock milliseconds of the last run - the honest cost. */
  took?: number;
}

export const optimizationStateAtom = atom<OptimizationState>({ status: "idle" });

/**
 * The input with its material resolved.
 *
 * The stored default cannot name one - it is written before any project
 * exists - and a project can lose the material a saved search referred to. In
 * both cases the search would go out with an id nothing answers to, so it is
 * resolved here rather than in the form: the form shows what will be searched
 * with, and this is what decides it.
 */
export const resolvedOptimizationInputAtom = atom((get) => {
  const input = get(optimizationInputAtom);
  const materials: MaterialDto[] = get(materialsAtom);
  if (materials.some((m) => m.id === input.material_id)) return input;
  return { ...input, material_id: materials[0]?.id ?? "" };
});

/** The search in flight, for the cancel button. Module state rather than an
 *  atom: a handle is not something to render or to undo. */
interface Search {
  handle: BatchHandle | null;
  cancelled: boolean;
}
let runningSearch: Search | null = null;

function stop(running: Search | null) {
  if (!running) return;
  running.cancelled = true;
  running.handle?.cancel();
}

/** Why the search as it is set up would have no meaning. */
export const optimizationProblemAtom = atom((get) =>
  setupProblem(get(resolvedOptimizationInputAtom), get(optimizerAtom), get(materialsAtom)),
);

/** Runs the search - on the batch worker, so that a search of minutes blocks
 *  no live recomputation and can be stopped. Nothing else in the app
 *  triggers it. */
export const runOptimizationAtom = atom(null, async (get, set) => {
  const setup = get(resolvedOptimizationInputAtom);
  const materials: MaterialDto[] = get(materialsAtom);
  const optimizer = get(optimizerAtom);
  const genetic = get(geneticParametersAtom);
  const settings = get(effectiveRuleSettingsAtom);
  const { result: previous, outcome: before, took: beforeTook } = get(optimizationStateAtom);

  stop(runningSearch);
  const problem = get(optimizationProblemAtom);
  if (problem) {
    set(optimizationStateAtom, { status: "failed", error: t(problem.key, problem.params) });
    return;
  }

  const running: Search = { handle: null, cancelled: false };
  runningSearch = running;
  const started = performance.now();
  const since = Date.now();
  let best: OptimizationResponse | null = null;
  let progress: OptimizationState["progress"];
  const report = (news: Partial<OptimizationProgress>) => {
    if (runningSearch !== running) return;
    progress = { ...progress, ...news };
    set(optimizationStateAtom, { status: "running", since, result: previous, outcome: before, progress });
  };
  set(optimizationStateAtom, { status: "running", since, result: previous, outcome: before });

  const ask: Ask = async (input) => {
    if (running.cancelled) throw new BatchCancelled();
    running.handle = batchClient.run({
      kind: "call",
      fn: "optimize",
      args: [
        JSON.stringify({
          materials: Object.fromEntries(materials.map((m) => [m.id, m])),
          input,
          optimizer,
          genetic,
          budget: DEFAULT_BUDGET,
        }),
      ],
    }, {
      onState: (json) => {
        const state = JSON.parse(json) as OptimizationProgress;
        if (setup.question !== "reserve") {
          report(state);
          // It carries the loads: an answer, should the search be stopped.
          if (state.best && (state.best.min_reserve_factor ?? Infinity) >= 1) {
            best = {
              ...state.best,
              candidates: [state.best],
              succeeded: true,
              last_improvement: null,
              checked_laminates: state.checked_laminates,
              constraint_evaluations: state.constraint_evaluations,
            };
          }
        } else {
          // One of a row of questions about raised loads: its reserve is
          // against those, and its end is not the end of the search.
          report({ layer_count: state.layer_count, checked_laminates: (best?.checked_laminates ?? 0) + state.checked_laminates });
        }
      },
    });
    try {
      return JSON.parse((await running.handle.promise) ?? "null") as OptimizationResponse;
    } catch (error) {
      // The core's words for "no stack within the limit" - an answer, not a
      // failure (OptimizationError::Exhausted).
      if (/no stack of up to \d+ plies|more plies do not help/.test(String(error))) return null;
      const spent = /looked at (\d+) stacking sequences without/.exec(String(error));
      if (spent) throw new Error(t(optimizer === "genetic" ? "comparison.opt.budget.genetic" : "comparison.opt.budget", { count: Number(spent[1]) }), { cause: error });
      throw error;
    }
  };
  const keepsRules = async ({ angles, symmetric }: Candidate) => {
    const rules = JSON.parse(
      await elamx.check_stacking_rules(JSON.stringify({ angles, symmetric, with_middle_layer: false, settings })),
    ) as RuleResult[];
    return rules.every((r) => r.passed);
  };

  try {
    const outcome = await search(setup, optimizer, get(candidateCountAtom), ask, keepsRules, (found) => {
      best = found;
      report({ best: found });
    });
    if (runningSearch !== running) return;
    set(optimizationStateAtom, {
      status: "done",
      result: outcome.result ?? undefined,
      outcome,
      took: performance.now() - started,
    });
  } catch (error) {
    // A newer run cancelled this one and has set its own state already.
    if (runningSearch !== running) return;
    if (error instanceof BatchCancelled) {
      // What was found until then is an answer too, with nothing proven.
      const found: OptimizationResponse | null = best;
      set(
        optimizationStateAtom,
        found
          ? {
              status: "cancelled",
              partial: true,
              result: found,
              outcome: { result: found, bound: null, setup, optimizer, rules: null },
              took: performance.now() - started,
            }
          : { status: "cancelled", result: previous, outcome: before, took: beforeTook },
      );
      return;
    }
    set(optimizationStateAtom, {
      status: "failed",
      error: error instanceof Error ? error.message : String(error),
      took: performance.now() - started,
    });
  } finally {
    if (runningSearch === running) runningSearch = null;
  }
});

/** How many of the best stacks a search reports (F4.4). The file's
 *  `<optimization>` has no place for it, so it is a setting of this app
 *  rather than part of the project. */
export const candidateCountAtom = atomWithStorage<number>(
  "elamx.optimization.candidates",
  10,
  createJSONStorage<number>(() => localStorage),
  { getOnInit: true },
);

/** Stops the running search, if there is one. */
export const cancelOptimizationAtom = atom(null, () => {
  stop(runningSearch);
});

/** A constraint of the given kind, at its own defaults. The load is for the
 *  user to enter. */
export function defaultConstraint(kind: ConstraintDto["kind"]): ConstraintDto {
  switch (kind) {
    case "clt":
      return { kind, loads: emptyLoads() };
    case "buckling":
      return {
        kind,
        input: {
          length: 500,
          width: 500,
          n_x: 0,
          n_y: 0,
          n_xy: 0,
          bc_x: "SS",
          bc_y: "SS",
          m: 20,
          n: 20,
          ansatz: "legendre",
          d_matrix: "standard",
          stiffeners: [],
          stiffeners_carry_load: false,
        },
      };
    case "deformation":
      return {
        kind,
        input: {
          length: 500,
          width: 500,
          bc_x: "SS",
          bc_y: "SS",
          m: 20,
          n: 20,
          ansatz: "legendre",
          d_matrix: "standard",
          loads: [{ kind: "Surface", name: "q", force: 0 }],
          stiffeners: [],
          max_displacement_z: 5,
        },
      };
    case "pressure_vessel":
      return {
        kind,
        input: { pressure: 0, radius: 250, radius_type: "Inner" },
      };
    case "tube":
      return {
        kind,
        input: {
          pressure: 0,
          radius: 50,
          radius_type: "Mean",
          axial_force: 0,
          bending_moment: 0,
          torque: 0,
          length: 500,
          end_caps: true,
        },
      };
  }
}
