import { describe, expect, it } from "vitest";
import { defaultMaterial } from "../constants";
import type { Candidate } from "../generated/Candidate";
import { emptyLoads, type CltResponse, type ConstraintDto, type MaterialDto, type OptimizationResponse, type OptimizerKindId } from "../types";
import { parseReserves } from "../reserve";
import { reserveOf as smallest, strengthVerdict } from "../strengthVerdict";
import { loadCoreInThread } from "../wasm";
import { defaultConstraint, defaultGeneticParameters, defaultOptimizationInput } from "../../store/optimizationAtoms";
import { proofOf, search, type Ask } from "./search";
import { anglesText, coreInput, parseAngles, scaleLoads, setupProblem, type OptimizationSetup } from "./setup";

const material: MaterialDto = { ...defaultMaterial(), id: "m" };
const load = (n_x: number, n_y = 0): ConstraintDto => ({ kind: "clt", loads: { ...emptyLoads(), n_x, n_y } });

/** A requirement of the given kind with a load to carry. */
function loaded(kind: ConstraintDto["kind"]): ConstraintDto {
  const constraint = defaultConstraint(kind);
  switch (constraint.kind) {
    case "clt":
      return { ...constraint, loads: { ...constraint.loads, n_x: 1000 } };
    case "buckling":
      return { ...constraint, input: { ...constraint.input, n_x: -1 } };
    case "deformation":
      return { ...constraint, input: { ...constraint.input, loads: [{ kind: "Surface", name: "q", force: 0.01 }] } };
    case "pressure_vessel":
      return { ...constraint, input: { ...constraint.input, pressure: 0.5 } };
    case "tube":
      return { ...constraint, input: { ...constraint.input, axial_force: -1000 } };
  }
}

const setup = (patch: Partial<OptimizationSetup> = {}): OptimizationSetup => ({
  ...defaultOptimizationInput("m"),
  angles: [0, 90],
  constraints: [load(300, 150)],
  ...patch,
});

async function asker(optimizer: OptimizerKindId): Promise<Ask> {
  const core = await loadCoreInThread();
  return async (input) => {
    try {
      return JSON.parse(
        core.optimize(
          JSON.stringify({ materials: { m: material }, input, optimizer, genetic: defaultGeneticParameters(), budget: 20000 }),
        ),
      ) as OptimizationResponse;
    } catch (error) {
      if (/no stack of up to \d+ plies/.test(String(error))) return null;
      throw error;
    }
  };
}
const run = async (s: OptimizationSetup, optimizer: OptimizerKindId, keeps: (c: Candidate) => boolean = () => true) =>
  search(s, optimizer, 10, await asker(optimizer), async (c) => keeps(c));

/** The best of every stack with up to `plies` written plies, each judged by
 *  the laminate analysis rather than by a search. */
async function bruteForce(s: OptimizationSetup, plies: number): Promise<number> {
  let best = 0;
  const visit = async (angles: number[]) => {
    if (angles.length > 0) best = Math.max(best, await reserveOf(s, angles));
    if (angles.length < plies) for (const a of s.angles) await visit([...angles, a]);
  };
  await visit([]);
  return best;
}
async function reserveOf(s: OptimizationSetup, angles: number[]): Promise<number> {
  const core = await loadCoreInThread();
  const { loads, transverse } = s.constraints[0] as Extract<ConstraintDto, { kind: "clt" }>;
  const clt = parseReserves<CltResponse>(
    core.compute_clt(
      JSON.stringify({
        laminate: {
          id: "x",
          name: "",
          symmetric: s.symmetric,
          with_middle_layer: false,
          invert_z: false,
          offset: 0,
          layers: angles.map((angle, i) => ({
            id: `${i}`,
            name: "",
            angle,
            thickness: s.thickness,
            material_id: "m",
            criterion_id: s.criterion_id,
          })),
        },
        materials: { m: material },
        loads,
        strains: { epsilon_x: 0, epsilon_y: 0, gamma_xy: 0, kappa_x: 0, kappa_y: 0, kappa_xy: 0 },
        use_strain: [false, false, false, false, false, false],
        transverse,
      }),
    ),
  );
  return smallest(strengthVerdict(clt, { m: material })) ?? Infinity;
}

describe("the highest reserve with N plies", () => {
  it("finds what trying every stack finds, and brackets it with the bound", async () => {
    const s = setup({ question: "reserve", plies: 8, symmetric: true });
    const truth = await bruteForce(s, 4);
    const outcome = await run(s, "exhaustive");
    expect(outcome.result!.layer_count).toBeLessThanOrEqual(8);
    // The search ends within half a percent of the best there is.
    expect(outcome.result!.min_reserve_factor).toBeLessThanOrEqual(truth * (1 + 1e-9));
    expect(outcome.result!.min_reserve_factor * 1.005).toBeGreaterThanOrEqual(truth);
    expect(outcome.bound!).toBeGreaterThan(truth);
    const proof = proofOf(outcome);
    expect(proof).toMatchObject({ state: "gap" });
    expect(proof.state === "gap" && proof.percent).toBeLessThan(0.51);
  });

  it("gives the reserve factor under the real loads, whatever the method", async () => {
    for (const optimizer of ["sequential", "todoroki"] as const) {
      const s = setup({ question: "reserve", plies: 12, symmetric: true, constraints: [load(5000, 2000)] });
      const { result, bound } = await run(s, optimizer);
      expect(result!.layer_count).toBeLessThanOrEqual(12);
      expect(result!.min_reserve_factor).toBeCloseTo(await reserveOf(s, result!.angles), 6);
      // Neither looks at every stack, so neither proves anything.
      expect(bound).toBeNull();
      expect(proofOf({ result, bound, setup: s })).toEqual({ state: "none" });
    }
  });

  it("counts the shear from transverse forces as the strength page does", async () => {
    Object.assign(material.additional_values, { "interlaminar.r13": 80, "interlaminar.r23": 50 });
    const constraint = { ...load(10), transverse: { q_x: 60, q_y: 20 } } as ConstraintDto;
    const s = setup({ question: "reserve", plies: 8, symmetric: true, constraints: [constraint] });
    const { result } = await run(s, "sequential");
    const truth = await reserveOf(s, result!.angles);
    expect(result!.min_reserve_factor / truth).toBeCloseTo(1, 6);
    // It is the shear that decides: without it there is far more.
    expect(await reserveOf({ ...s, constraints: [load(10)] }, result!.angles)).toBeGreaterThan(2 * truth);
    expect(setupProblem(s, "sequential", [material])).toBeNull();
    const bare = { ...material, additional_values: {} };
    expect(setupProblem(s, "sequential", [bare])?.key).toBe("strength.shear.missing");
    // Transverse forces alone are a load too.
    expect(setupProblem({ ...s, constraints: [{ ...load(0), transverse: { q_x: 60, q_y: 0 } } as ConstraintDto] }, "sequential", [material])).toBeNull();
  });

  it("answers for loads no such stack carries: the reserve is then below 1", async () => {
    const { result } = await run(setup({ question: "reserve", plies: 4, constraints: [load(1e5)] }), "sequential");
    expect(result!.min_reserve_factor).toBeGreaterThan(0);
    expect(result!.min_reserve_factor).toBeLessThan(1);
  });

  it("scales every kind of requirement", async () => {
    for (const kind of ["clt", "buckling", "deformation", "pressure_vessel", "tube"] as const) {
      const constraint = loaded(kind);
      // One angle and one stack to judge: eight plies of it.
      const s = setup({ question: "reserve", plies: 8, symmetric: true, angles: [0], constraints: [constraint] });
      const { result } = await run(s, "sequential");
      const rf = result!.min_reserve_factor;
      expect(rf, kind).toBeGreaterThan(0);
      const ask = await asker("sequential");
      const under = (factor: number) =>
        ask({ ...coreInput(s, "sequential"), constraints: [scaleLoads(constraint, rf * factor)] });
      expect((await under(0.9999))!.layer_count, kind).toBeLessThanOrEqual(8);
      expect(await under(1.006), kind).toBeNull();
    }
    // The buckling of a tube is a search of its own for each stack.
  }, 30_000);
});

describe("the smallest thickness", () => {
  it("is the core's answer, unchanged", async () => {
    const s = setup({ symmetric: true });
    for (const optimizer of ["sequential", "todoroki", "genetic", "exhaustive"] as const) {
      const direct = await (await asker(optimizer))({ ...setup(), ...s, n_candidates: 10 });
      const { result, bound } = await run(s, optimizer);
      expect(result).toEqual(direct);
      expect(bound).toBe(optimizer === "exhaustive" ? direct!.layer_count : null);
    }
  });

  it("is only called proven after a complete search", async () => {
    expect(proofOf(await run(setup(), "exhaustive"))).toEqual({ state: "proven" });
    expect(proofOf(await run(setup(), "genetic"))).toEqual({ state: "none" });
  });

  it("has no answer where no stack carries the loads", async () => {
    const { result } = await run(setup({ max_layers: 3, constraints: [load(1e6)] }), "sequential");
    expect(result).toBeNull();
  });
});

describe("the stacking rules", () => {
  it("pick the best stack that keeps to them", async () => {
    const free = await run(setup({ symmetric: true }), "exhaustive");
    const second = free.result!.candidates[1];
    const ruled = await run(setup({ rules: true }), "exhaustive", (c) => c.angles.join() === second.angles.join());
    expect(ruled.rules!.kept).toBe(true);
    expect(ruled.result!.angles).toEqual(second.angles);
    expect(ruled.result!.symmetric).toBe(true);
  });

  it("say so when no stack found keeps to them", async () => {
    const { rules, result } = await run(setup({ rules: true }), "exhaustive", () => false);
    expect(rules).toMatchObject({ kept: false });
    expect(result).not.toBeNull();
  });
});

describe("the setup of a search", () => {
  it("keeps what the core does not know out of its input", () => {
    const input = coreInput(setup({ question: "reserve", plies: 9, rules: true }), "sequential");
    expect(input).toMatchObject({ symmetric: true, max_layers: 4 });
    expect(Object.keys(input)).not.toEqual(expect.arrayContaining(["question"]));
    expect(coreInput(setup({ question: "reserve", plies: 9 }), "sequential").max_layers).toBe(9);
    expect(coreInput(setup(), "sequential").max_layers).toBe(200);
  });

  it("refuses a material without the strengths the criterion needs", () => {
    const bare = [{ ...material, r_nor_com: 0 }];
    expect(setupProblem(setup(), "sequential", bare)?.key).toBe("comparison.opt.strengthMissing");
    expect(setupProblem(setup({ constraints: [loaded("buckling")] }), "sequential", bare)).toBeNull();
    expect(setupProblem(setup(), "sequential", [material])).toBeNull();
    expect(setupProblem(setup({ constraints: [] }), "sequential", [material])).not.toBeNull();
    expect(setupProblem(setup({ question: "reserve", plies: 1, rules: true }), "sequential", [material])).not.toBeNull();
  });

  it("reads angles as they are written", () => {
    expect(parseAngles("0/±45/90")).toEqual([0, 45, -45, 90]);
    expect(parseAngles("0, 45, -45, 90")).toEqual([0, 45, -45, 90]);
    expect(parseAngles("0 90 0")).toEqual([0, 90]);
    expect(parseAngles("0/22,5")).toEqual([0, 22.5]);
    expect(parseAngles("0/4x")).toBeNull();
    expect(parseAngles(" ")).toEqual([]);
    expect(anglesText([0, 45, -45, 90], String)).toBe("0/±45/90");
    expect(anglesText([-45, 45], String)).toBe("-45/45");
  });
});
