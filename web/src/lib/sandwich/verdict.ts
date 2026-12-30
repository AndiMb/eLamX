import type { SandwichCheck } from "../generated/SandwichCheck";
import type { SandwichInput } from "../generated/SandwichInput";
import type { SandwichReserve } from "../generated/SandwichReserve";
import type { SandwichSummary } from "../generated/SandwichSummary";

/** A check that was not made, or not in full. */
export interface MissingCheck {
  check: SandwichCheck;
  /** `mesh`: there is a factor, but the mesh makes it too high. */
  why: "strength" | "no_result" | "mesh";
}

/** The core strengths left at 0, by the check that would need them. */
export function missingCoreStrengths(input: SandwichInput): { check: SandwichCheck; fields: (keyof SandwichInput)[] }[] {
  return (
    [
      ["core_shear", ["core_shear_l", "core_shear_w"]],
      ["core_normal", ["core_tension", "core_compression"]],
    ] as const
  ).flatMap(([check, all]) => {
    const fields = all.filter((field) => !(input[field] > 0));
    return fields.length > 0 ? [{ check, fields }] : [];
  });
}

/** A bound above this is beyond what the coarseness of a mesh could hide. */
const FAR = 100;

/** Everything that stands between the calculated factors and a complete answer. */
export function missingChecks(input: SandwichInput, summary: SandwichSummary): MissingCheck[] {
  const missing: MissingCheck[] = missingCoreStrengths(input).map(({ check }) => ({ check, why: "strength" }));
  for (const warning of summary.warnings) {
    if (warning.kind === "coarse_mesh") {
      // Under loads that hardly press the factor is only a bound, far below the
      // exact one. What a finer mesh would take away does not matter there.
      const factor = summary.reserves.find((r) => r.check === "buckling")?.value ?? 0;
      if (!(summary.buckling_bound && factor > FAR)) missing.push({ check: "buckling", why: "mesh" });
    } else missing.push({ check: warning.check, why: warning.kind === "no_result" ? "no_result" : "strength" });
  }
  // Whatever the core says: what belongs to the task and has no line is missing
  const inPlane = input.structure === "plate" && [input.nx, input.ny, input.nxy].some((n) => n !== 0);
  const expected: SandwichCheck[] = [
    "face_top",
    "face_bottom",
    "core_shear",
    "core_normal",
    "wrinkling_formula_top",
    "wrinkling_formula_bottom",
    ...(inPlane ? (["buckling"] as const) : []),
  ];
  for (const check of expected) {
    const listed = summary.reserves.some((r) => r.check === check) || missing.some((m) => m.check === check);
    if (!listed) missing.push({ check, why: "no_result" });
  }
  // The loss of stability first: it comes without warning and the line may be cut off
  return missing.sort((a, b) => Number(isStability(b.check)) - Number(isStability(a.check)));
}

const isStability = (check: SandwichCheck) => check === "buckling" || check.startsWith("wrinkling");

/** Whether buckling, wrinkling or both are among them. */
export function missingStability(missing: readonly MissingCheck[]): "buckling" | "wrinkling" | "both" | null {
  const buckling = missing.some((m) => m.check === "buckling");
  const wrinkling = missing.some((m) => m.check.startsWith("wrinkling"));
  return buckling && wrinkling ? "both" : buckling ? "buckling" : wrinkling ? "wrinkling" : null;
}

export interface SandwichVerdict {
  /** `holds` only when nothing is missing. */
  state: "holds" | "fails" | "unknown" | "unloaded";
  critical: SandwichReserve | null;
  missing: MissingCheck[];
}

export function sandwichVerdict(input: SandwichInput, summary: SandwichSummary): SandwichVerdict {
  const critical = summary.reserves.find((r) => r.check === summary.critical && r.value !== null) ?? null;
  const missing = missingChecks(input, summary);
  const state =
    critical !== null && critical.value! < 1 ? "fails" : missing.length > 0 ? "unknown" : critical === null ? "unloaded" : "holds";
  return { state, critical, missing };
}
