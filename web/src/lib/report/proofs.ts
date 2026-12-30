// The checks of joints, profiles, holes, tubes and corners, calculated for the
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
import type { MaterialDto } from "../types";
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

export type Proof =
  | ProofOf<"boltedJoint", BoltedJointInput, BoltedJointResult>
  | ProofOf<"bondedJoint", BondedJointInput, BondedJointResult>
  | ProofOf<"profile", ProfileInput, ProfileResult>
  | ProofOf<"notch", CutoutInput, NotchResult>
  | ProofOf<"tube", PressureVesselInput, TubeResult>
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

/** In the order the report has them. */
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
  { id: "notch", kind: "cutout", applies: (input) => Boolean((input as CutoutInput).notch), method: "compute_notch" },
  { id: "tube", kind: "pressureVessel", applies: (input) => isTube(input as PressureVesselInput), method: "compute_tube" },
  { id: "corner", kind: "springIn", applies: (input) => Boolean((input as SpringInInput).opening_moment), method: "compute_corner_unfolding" },
];

interface Calculation {
  kind: ModuleType;
  name: string;
  input: unknown;
}

const kindOf = ({ kind, input }: Calculation) => PROOFS.find((p) => p.kind === kind && p.applies(input as object));

/** Whether a calculation is a check the report has a part for. */
export const isProof = (calculation: Calculation) => kindOf(calculation) !== undefined;

/** Whether that part says all there is to it: the angle of a corner is a
 *  result of its own beside the check. */
export const isCoveredByProof = (calculation: Calculation) => calculation.kind !== "springIn" && isProof(calculation);

type RawCall = (method: WasmEntryPoint, request: string) => Promise<string>;

async function ask<R>(compute: RawCall, method: WasmEntryPoint, request: object): Promise<Answer<R>> {
  try {
    const { result, quantities } = JSON.parse(await compute(method, JSON.stringify(request))) as { result: R; quantities: Quantity[] };
    return { result, quantities };
  } catch (error) {
    return { error: error instanceof Error ? error.message : String(error) };
  }
}

/** Several of a kind need a name each, if only their number. */
const nameOf = (own: readonly { name: string }[], i: number) => (own.length > 1 ? own[i].name || `${i + 1}` : "");

/** The checks among a laminate's calculations, one after the other. */
export async function solveProofs(
  calculations: readonly Calculation[],
  config: LaminateConfig,
  laminates: readonly LaminateConfig[],
  materials: Record<string, MaterialDto>,
  compute: RawCall,
): Promise<Proof[]> {
  const laminate = laminateDtoOf(config);
  const solved: Proof[] = [];
  for (const kind of PROOFS) {
    const own = calculations.filter((c) => kindOf(c) === kind);
    for (const [i, { input }] of own.entries()) {
      const id = kind.second?.of(input as never) ?? null;
      const second = id === null ? undefined : laminates.find((l) => l.id === id);
      const request = {
        laminate,
        materials,
        input,
        ...(kind.second && { [kind.second.field]: second ? laminateDtoOf(second) : null }),
      };
      solved.push({
        proof: kind.id,
        name: nameOf(own, i),
        input,
        other: id === null ? undefined : (second?.name ?? null),
        answer: await ask(compute, kind.method, request),
      } as Proof);
    }
  }
  return solved;
}

/** The project's series of tests that have values. */
export async function solveTests(entries: readonly AnalysisEntry[], compute: RawCall): Promise<TestSeries[]> {
  const own = (entries as AnalysisEntry<CouponInput>[]).filter(({ input }) => input.values.trim() !== "");
  const solved: TestSeries[] = [];
  for (const [i, { input }] of own.entries()) {
    solved.push({ proof: "testEvaluation", name: nameOf(own, i), input, answer: await ask(compute, "compute_coupon_test", { input }) });
  }
  return solved;
}
