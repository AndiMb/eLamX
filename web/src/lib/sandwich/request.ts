import type { SandwichPanel } from "../generated/SandwichPanel";
import type { SandwichRequest } from "../generated/SandwichRequest";
import type { CltRequest, LaminateDto } from "../types";

/** What keeps a sandwich from being calculated, before the core is asked. */
export type RequestProblem = "noLaminate" | "noLower" | "gone";

type Faces = { laminate: LaminateDto; materials: CltRequest["materials"] };

/** The request for a panel, or why there is none. `face` finds a laminate of the
 *  project, null for one that has been deleted.
 *
 *  Materials go by their id instead of their name: the core names them in what it
 *  reports, and to rename one must not make a result look out of date. */
export function sandwichRequest(
  { upper_laminate, lower_laminate, mirrored, values }: SandwichPanel,
  face: (id: string) => Faces | null,
): { request: SandwichRequest } | { problem: RequestProblem } {
  if (upper_laminate === null) return { problem: "noLaminate" };
  if (!mirrored && lower_laminate === null) return { problem: "noLower" };
  const upper = face(upper_laminate);
  const lower = mirrored ? null : face(lower_laminate!);
  if (!upper || (!mirrored && !lower)) return { problem: "gone" };
  const materials = Object.fromEntries(
    Object.entries({ ...upper.materials, ...lower?.materials }).map(([id, material]) => [id, { ...material!, name: id }]),
  );
  return { request: { input: values, upper: upper.laminate, lower: lower?.laminate ?? null, materials } };
}
