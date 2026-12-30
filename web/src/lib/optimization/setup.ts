// What is asked of the optimisation, and whether it can be answered.
import type { MessageKey, MessageParams } from "../../i18n";
import type { ConstraintDto, MaterialDto, OptimizationInputDto, OptimizerKindId } from "../types";
import { normalizeLayerAngle, parseAngleStack } from "../angleStack";
import { hasStrengthsFor } from "../strengthVerdict";

export type OptimizationQuestion = "thickness" | "reserve";

/** The core's input, and beside it what only this app asks. The core and the
 *  project file know nothing of the three, so an old project without them
 *  asks what it always asked: the smallest thickness, without rules. */
export type OptimizationSetup = OptimizationInputDto & {
  question?: OptimizationQuestion;
  /** Plies of the whole laminate, for the question of the highest reserve. */
  plies?: number;
  rules?: boolean;
};

export const DEFAULT_PLIES = 16;

/** What a search method can do. A new one is described here, and the page
 *  shows what it proves without being changed. */
export interface MethodTraits {
  /** Not finding a stack means that there is none: the search has looked at
   *  every one its settings allow. */
  complete: boolean;
  /** It finds one stack only, so there is no list to choose from. */
  single: boolean;
}

export const METHODS: Record<OptimizerKindId, MethodTraits> = {
  sequential: { complete: false, single: true },
  todoroki: { complete: false, single: false },
  genetic: { complete: false, single: false },
  exhaustive: { complete: true, single: false },
};

/** Buckling and deflection need a symmetric stack, and the core forces one. */
export function isSymmetric(setup: OptimizationSetup, optimizer: OptimizerKindId): boolean {
  return (
    setup.symmetric ||
    setup.rules === true ||
    optimizer === "todoroki" ||
    setup.constraints.some((c) => c.kind === "buckling" || c.kind === "deformation")
  );
}

/** The input as the core takes it. */
export function coreInput(setup: OptimizationSetup, optimizer: OptimizerKindId): OptimizationInputDto {
  const { question, plies = DEFAULT_PLIES, rules, ...input } = setup;
  const symmetric = isSymmetric(setup, optimizer);
  return {
    ...input,
    symmetric: rules ? true : input.symmetric,
    // The core counts the plies that are written down: half of a symmetric
    // stack.
    max_layers: question === "reserve" ? (symmetric ? Math.floor(plies / 2) : plies) : input.max_layers,
  };
}

/** All loads times a factor: the reserve factors are then divided by it. */
export function scaleLoads(constraint: ConstraintDto, factor: number): ConstraintDto {
  switch (constraint.kind) {
    case "clt": {
      const loads = { ...constraint.loads };
      for (const key of Object.keys(loads) as (keyof typeof loads)[]) loads[key] *= factor;
      const { transverse } = constraint;
      return { ...constraint, loads, ...(transverse ? { transverse: { q_x: transverse.q_x * factor, q_y: transverse.q_y * factor } } : {}) };
    }
    case "buckling": {
      const { n_x, n_y, n_xy } = constraint.input;
      return { ...constraint, input: { ...constraint.input, n_x: n_x * factor, n_y: n_y * factor, n_xy: n_xy * factor } };
    }
    case "deformation":
      return {
        ...constraint,
        input: { ...constraint.input, loads: constraint.input.loads.map((l) => ({ ...l, force: l.force * factor })) },
      };
    case "pressure_vessel":
      return { ...constraint, input: { ...constraint.input, pressure: constraint.input.pressure * factor } };
    case "tube": {
      const { pressure, axial_force = 0, bending_moment = 0, torque = 0 } = constraint.input;
      return {
        ...constraint,
        input: {
          ...constraint.input,
          pressure: pressure * factor,
          axial_force: axial_force * factor,
          bending_moment: bending_moment * factor,
          torque: torque * factor,
        },
      };
    }
  }
}

/** Whether the shear between the plies counts as well. */
const sheared = (c: ConstraintDto) => c.kind === "clt" && c.transverse !== undefined && (c.transverse.q_x !== 0 || c.transverse.q_y !== 0);

/** A requirement without a load asks for nothing: every stack would do. */
function isUnloaded(constraint: ConstraintDto): boolean {
  switch (constraint.kind) {
    case "clt":
      return !sheared(constraint) && Object.values(constraint.loads).every((v) => v === 0);
    case "buckling":
      return constraint.input.n_x === 0 && constraint.input.n_y === 0 && constraint.input.n_xy === 0;
    case "deformation":
      return constraint.input.loads.every((l) => l.force === 0);
    case "pressure_vessel":
      return constraint.input.pressure === 0;
    case "tube": {
      const { pressure, axial_force = 0, bending_moment = 0, torque = 0 } = constraint.input;
      return [pressure, axial_force, bending_moment, torque].every((v) => v === 0);
    }
  }
}

export interface SetupProblem {
  key: MessageKey;
  params?: MessageParams;
}

/** Why a search would have no meaning, or null. */
export function setupProblem(
  setup: OptimizationSetup,
  optimizer: OptimizerKindId,
  materials: readonly MaterialDto[],
): SetupProblem | null {
  if (setup.constraints.length === 0) return { key: "comparison.opt.requirements.none" };
  if (setup.constraints.some(isUnloaded)) return { key: "comparison.opt.loadMissing" };
  if (setup.angles.length === 0) return { key: "comparison.opt.angles.empty" };
  if (!(setup.thickness > 0)) return { key: "comparison.opt.thickness" };
  const min = isSymmetric(setup, optimizer) ? 2 : 1;
  if (setup.question === "reserve" && !((setup.plies ?? DEFAULT_PLIES) >= min)) {
    return { key: "comparison.opt.pliesFew", params: { min } };
  }
  const material = materials.find((m) => m.id === setup.material_id);
  // Without a strength the core still has a number, and it is the wrong one:
  // some criteria then never see a failure at all.
  const judgesStrength = setup.constraints.some((c) => c.kind === "clt" || c.kind === "pressure_vessel" || c.kind === "tube");
  const criteria = [setup.criterion_id, ...(setup.extra_criteria ?? [])];
  if (material && judgesStrength && !criteria.every((c) => hasStrengthsFor(material, c))) {
    return { key: "comparison.opt.strengthMissing", params: { name: material.name } };
  }
  const given = (key: string) => (material?.additional_values[key] ?? 0) > 0;
  if (material && setup.constraints.some(sheared) && !(given("interlaminar.r13") && given("interlaminar.r23"))) {
    return { key: "strength.shear.missing", params: { names: material.name } };
  }
  return null;
}

/** Reads a list of angles: `0/±45/90`, `0, 45, -45, 90` or `0 90`. Null where
 *  something in it is no angle. Each angle once. */
export function parseAngles(text: string): number[] | null {
  const trimmed = text.trim();
  if (trimmed === "") return [];
  // With slashes a comma is a decimal comma, without them it separates.
  const list = trimmed.includes("/") ? trimmed : trimmed.split(/[;\s]+|,\s*/).filter(Boolean).join("/");
  const angles = parseAngleStack(list);
  if (!angles) return null;
  return [...new Set(angles.map((a) => (normalizeLayerAngle(a) === -90 ? 90 : normalizeLayerAngle(a) + 0)))];
}

/** The list as it is typed: `0/±45/90`. */
export function anglesText(angles: readonly number[], format: (angle: number) => string): string {
  const out: string[] = [];
  for (let i = 0; i < angles.length; i++) {
    const pair = angles[i] > 0 && angles[i] !== 90 && angles[i + 1] === -angles[i];
    out.push(pair ? `±${format(angles[i])}` : format(angles[i]));
    if (pair) i++;
  }
  return out.join("/");
}
