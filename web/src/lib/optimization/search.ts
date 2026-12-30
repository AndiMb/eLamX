// The two questions, answered with the searches the core has.
//
// "Smallest thickness" is the question the core's searches answer. "Highest
// reserve with N plies" is put to them as a row of such questions: every
// reserve factor is inversely proportional to the loads, so a stack found
// under s times the loads has a reserve factor of at least s. The loads are
// raised until nothing is found any more.
import type { Candidate } from "../generated/Candidate";
import type { OptimizationInputDto, OptimizationResponse, OptimizerKindId } from "../types";
import { coreInput, METHODS, scaleLoads, type OptimizationSetup } from "./setup";

/** What a search found and what it showed. `bound` is what no stack can beat:
 *  plies for the smallest thickness, a reserve factor for the highest reserve.
 *  Null where the method proves nothing. */
export interface SearchOutcome {
  /** The core's own answer, for the best stack; null when none was found. */
  result: OptimizationResponse | null;
  bound: number | null;
  /** What was asked - the form may have changed since. */
  setup: OptimizationSetup;
  optimizer: OptimizerKindId;
  /** With the rules on: whether the stack shown keeps to them, and how many
   *  were there to choose from. */
  rules: { kept: boolean; checked: number } | null;
}

/** One question to the core; null when no stack within the limit carries the
 *  loads. Anything else that goes wrong is thrown. */
export type Ask = (input: OptimizationInputDto) => Promise<OptimizationResponse | null>;

/** How close the loads are narrowed down: half a percent. */
const TOLERANCE = 1.005;
/** From loads a billion times too high to any reserve there is. */
const MAX_CALLS = 60;

const byReserve = (a: Candidate, b: Candidate) => b.min_reserve_factor - a.min_reserve_factor || a.layer_count - b.layer_count;

function merge(pool: Candidate[], found: Candidate[]): Candidate[] {
  const all = new Map(pool.map((c) => [c.angles.join("/"), c]));
  for (const c of found) all.set(c.angles.join("/"), c);
  return [...all.values()].sort(byReserve);
}

/** How many of the core's candidates to ask for; with rules as many as there
 *  are to choose from. */
export const MAX_CANDIDATES = 50;

export async function search(
  setup: OptimizationSetup,
  optimizer: OptimizerKindId,
  candidates: number,
  ask: Ask,
  keepsRules: (stack: Candidate) => Promise<boolean>,
  onBest: (best: OptimizationResponse) => void = () => {},
): Promise<SearchOutcome> {
  const { complete } = METHODS[optimizer];
  const input = { ...coreInput(setup, optimizer), n_candidates: setup.rules ? MAX_CANDIDATES : candidates };
  let result: OptimizationResponse | null;
  let bound: number | null = null;

  if (setup.question === "reserve") {
    ({ result, bound } = await highestReserve(input, ask, onBest));
    if (!complete) bound = null;
  } else {
    result = await ask(input);
    if (complete && result) bound = result.layer_count;
  }

  let rules: SearchOutcome["rules"] = null;
  if (setup.rules && result) {
    const all = result.candidates;
    const kept: Candidate[] = [];
    for (const c of all) if (await keepsRules(c)) kept.push(c);
    rules = { kept: kept.length > 0, checked: all.length };
    if (kept.length > 0) result = { ...result, ...kept[0], candidates: kept };
  }
  if (result) result = { ...result, candidates: result.candidates.slice(0, candidates) };
  return { result, bound, setup, optimizer, rules };
}

async function highestReserve(
  input: OptimizationInputDto,
  ask: Ask,
  onBest: (best: OptimizationResponse) => void,
): Promise<{ result: OptimizationResponse | null; bound: number | null }> {
  let result: OptimizationResponse | null = null;
  let pool: Candidate[] = [];
  let checked = 0;
  let evaluations = 0;
  let best = 0;
  let failed = Infinity;
  let factor = 1;

  for (let call = 0; call < MAX_CALLS; call++) {
    const found = await ask({ ...input, constraints: input.constraints.map((c) => scaleLoads(c, factor)) });
    if (found) {
      checked += found.checked_laminates;
      evaluations += found.constraint_evaluations;
      // Nothing loads the stack: there is no reserve to raise.
      if (!Number.isFinite(found.min_reserve_factor ?? Infinity)) return { result: found, bound: null };
      const scale = factor;
      const real = <T extends { min_reserve_factor: number }>(c: T): T => ({ ...c, min_reserve_factor: c.min_reserve_factor * scale });
      pool = merge(pool, found.candidates.map(real));
      if (found.min_reserve_factor * factor > best) {
        best = found.min_reserve_factor * factor;
        result = real(found);
      }
      result = { ...result!, checked_laminates: checked, constraint_evaluations: evaluations, candidates: pool.slice(0, MAX_CANDIDATES) };
      onBest(result);
    } else {
      failed = Math.min(failed, factor);
    }
    if (best > 0 && failed < Infinity) {
      if (failed / best <= TOLERANCE) break;
      factor = Math.sqrt(best * failed);
    } else if (best > 0) {
      factor = best * 1.5;
    } else {
      factor /= 4;
      if (factor < 1e-9) break;
    }
  }
  return { result, bound: failed < Infinity ? failed : null };
}

export type Proof =
  | { state: "none" }
  /** Nothing better exists. */
  | { state: "proven" }
  /** The best there can be lies between the stack found and the bound. */
  | { state: "gap"; bound: number; percent: number };

/** What is proven about the answer, whatever method gave it. */
export function proofOf({ result, bound, setup }: Pick<SearchOutcome, "result" | "bound" | "setup">): Proof {
  if (!result || bound === null || !(bound > 0)) return { state: "none" };
  if (setup.question === "reserve") {
    return { state: "gap", bound, percent: Math.max(0, (bound / result.min_reserve_factor - 1) * 100) };
  }
  if (result.layer_count <= bound) return { state: "proven" };
  return { state: "gap", bound, percent: (result.layer_count / bound - 1) * 100 };
}
