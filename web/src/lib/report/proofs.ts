// The joints, profiles, holes, vessels and corners, calculated for the
// report: which calculations are one, and what the core is asked for.
//
// Asked for as raw data: that has the ordinary answer in it and every single
// value with its name and unit, so nothing the page shows is missing here.

import type { AnalysisEntry } from "../../store/analyses";
import { laminateDtoOf } from "../../store/derivedAtoms";
import type { LaminateConfig } from "../../store/laminateAtoms";
import type { BoltedJointInput } from "../generated/BoltedJointInput";
import type { BoltedJointResult } from "../generated/BoltedJointResult";
import type { BondedJointInput } from "../generated/BondedJointInput";
import type { BondedJointResult } from "../generated/BondedJointResult";
import type { CornerResult } from "../generated/CornerResult";
import type { CouponInput } from "../generated/CouponInput";
import type { CouponResult } from "../generated/CouponResult";
import type { CutoutInput } from "../generated/CutoutInput";
import type { NotchResult } from "../generated/NotchResult";
import type { PressureVesselInput } from "../generated/PressureVesselInput";
import type { ProfileInput } from "../generated/ProfileInput";
import type { ProfileResult } from "../generated/ProfileResult";
import type { Quantity } from "../generated/Quantity";
import type { SpringInInput } from "../generated/SpringInInput";
import type { TubeResult } from "../generated/TubeResult";
import { isTube } from "../isTube";
import type { ModuleType } from "../moduleRegistry";
import { knownReserves } from "../knownReserves";
import { parseReserves } from "../reserve";
import { strengthVerdict, type StrengthVerdict } from "../strengthVerdict";
import type { CutoutResponse, LayerContributionDto, LayerResultDto, MaterialDto, PressureVesselResponse, SpringInResponse } from "../types";
import type { WasmEntryPoint } from "../wasm.worker";

export type Answer<R> = { result: R; quantities: Quantity[] } | { error: string };

interface ProofOf<P extends string, I, R> {
  proof: P;
  /** Tells several of a kind apart, empty for the only one. */
  name: string;
  input: I;
  /** The second laminate: null if the file names one the project has not. */
  other?: string | null;
  answer: Answer<R>;
}

/** What the plies of a vessel's wall come to, as on its page. */
export interface Wall {
  verdict: StrengthVerdict;
  /** With the reserves unknown where a strength is missing. */
  layers: LayerResultDto[];
  /** The materials without one. */
  missing: string[];
}

export type Proof =
  | ProofOf<"boltedJoint", BoltedJointInput, BoltedJointResult>
  | ProofOf<"bondedJoint", BondedJointInput, BondedJointResult>
  | ProofOf<"profile", ProfileInput, ProfileResult>
  | ProofOf<"cutout", CutoutInput, CutoutResponse>
  | ProofOf<"notch", CutoutInput, NotchResult>
  | (ProofOf<"vessel", PressureVesselInput, PressureVesselResponse> & { wall?: Wall })
  | ProofOf<"tube", PressureVesselInput, TubeResult>
  | ProofOf<"springIn", SpringInInput, SpringInResponse>
  | ProofOf<"corner", SpringInInput, CornerResult>;

export type ProofId = Proof["proof"];

export type TestSeries = ProofOf<"testEvaluation", CouponInput, CouponResult>;

interface ProofKind {
  id: ProofId;
  /** Whose calculations are one, and which of them. */
  kind: ModuleType;
  applies: (input: object) => boolean;
  method: WasmEntryPoint;
  /** The second laminate it may name, and what the request calls it. */
  second?: { field: "partner" | "flange"; of: (input: never) => string | null };
}

const always = () => true;

/** In the order the report has them. A calculation can be two of them: a
 *  corner has its angle and its check. */
const PROOFS: readonly ProofKind[] = [
  {
    id: "boltedJoint",
    kind: "boltedJoint",
    applies: always,
    method: "compute_bolted_joint",
    second: { field: "partner", of: ({ partner }: BoltedJointInput) => (partner.kind === "laminate" ? partner.uuid : null) },
  },
  {
    id: "bondedJoint",
    kind: "bondedJoint",
    applies: always,
    method: "compute_bonded_joint",
    second: { field: "partner", of: ({ partner }: BondedJointInput) => partner },
  },
  {
    id: "profile",
    kind: "profile",
    applies: always,
    method: "compute_profile",
    second: { field: "flange", of: ({ flange }: ProfileInput) => flange },
  },
  { id: "cutout", kind: "cutout", applies: always, method: "compute_cutout" },
  { id: "notch", kind: "cutout", applies: (input) => Boolean((input as CutoutInput).notch), method: "compute_notch" },
  { id: "vessel", kind: "pressureVessel", applies: (input) => !isTube(input as PressureVesselInput), method: "compute_pressure_vessel" },
  { id: "tube", kind: "pressureVessel", applies: (input) => isTube(input as PressureVesselInput), method: "compute_tube" },
  { id: "springIn", kind: "springIn", applies: always, method: "compute_spring_in" },
  { id: "corner", kind: "springIn", applies: (input) => Boolean((input as SpringInInput).opening_moment), method: "compute_corner_unfolding" },
];

interface Calculation {
  kind: ModuleType;
  name: string;
  input: unknown;
}

/** Whether the report has a part for a calculation among these. */
export const isProof = ({ kind, input }: Calculation) => PROOFS.some((p) => p.kind === kind && p.applies(input as object));

type RawCall = (method: WasmEntryPoint, request: string) => Promise<string>;

async function ask<R>(compute: RawCall, method: WasmEntryPoint, request: object): Promise<Answer<R>> {
  try {
    const { result, quantities } = parseReserves<{ result: R; quantities: Quantity[] }>(await compute(method, JSON.stringify(request)));
    return { result, quantities };
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
}

/** Several of a kind need a name each, if only their number. */
const nameOf = (own: readonly { name: string }[], i: number) => (own.length > 1 ? own[i].name || `${i + 1}` : "");

function wallOf(layers: LayerResultDto[], pressure: number, plies: readonly LayerContributionDto[], materials: Record<string, MaterialDto>): Wall {
  const known = knownReserves(layers, plies, materials);
  return {
    verdict: pressure === 0 ? { state: "unloaded" } : strengthVerdict({ layer_results: layers, layer_contributions: plies }, materials),
    layers: known.layers,
    missing: known.missing.map((id) => materials[id]?.name ?? "?"),
  };
}

/** The checks among a laminate's calculations, one after the other. `plies`
 *  are those of the laminate, for the strengths of a vessel's wall. */
export async function solveProofs(
  calculations: readonly Calculation[],
  config: LaminateConfig,
  laminates: readonly LaminateConfig[],
  materials: Record<string, MaterialDto>,
  compute: RawCall,
  plies: readonly LayerContributionDto[],
): Promise<Proof[]> {
  const laminate = laminateDtoOf(config);
  const solved: Proof[] = [];
  // By calculation, so that the two results of one stand together.
  for (const module of new Set(PROOFS.map((p) => p.kind))) {
    const own = calculations.filter((c) => c.kind === module);
    const asked = own.flatMap(({ input }, i) => PROOFS.filter((p) => p.kind === module && p.applies(input as object)).map((kind) => ({ kind, input, i })));
    for (const { kind, input, i } of asked) {
      const id = kind.second?.of(input as never) ?? null;
      const second = id === null ? undefined : laminates.find((l) => l.id === id);
      const request = {
        laminate,
        materials,
        input,
        ...(kind.second && { [kind.second.field]: second ? laminateDtoOf(second) : null }),
      };
      const answer = await ask<PressureVesselResponse>(compute, kind.method, request);
      const wall =
        kind.id === "vessel" && "result" in answer
          ? wallOf(answer.result.layer_results, (input as PressureVesselInput).pressure, plies, materials)
          : undefined;
      solved.push({
        proof: kind.id,
        name: nameOf(own, i),
        input,
        other: id === null ? undefined : (second?.name ?? null),
        answer,
        ...(wall && { wall }),
      } as unknown as Proof);
    }
  }
  return solved;
}

/** Whether a series of tests has anything to evaluate. */
export const hasTests = ({ input }: Pick<AnalysisEntry, "input">) => (input as CouponInput).values.trim() !== "";

/** The project's series of tests that have values. */
export async function solveTests(entries: readonly AnalysisEntry[], compute: RawCall): Promise<TestSeries[]> {
  const own = (entries as AnalysisEntry<CouponInput>[]).filter(hasTests);
  const solved: TestSeries[] = [];
  for (const [i, { input }] of own.entries()) {
    solved.push({ proof: "testEvaluation", name: nameOf(own, i), input, answer: await ask(compute, "compute_coupon_test", { input }) });
  }
  return solved;
}
