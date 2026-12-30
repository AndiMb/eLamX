// The reserve factor a snapshot recorded where there was none.
//
// Until 3.3 the core answered 0 for a ply without strengths, and a snapshot
// wrote that down. Its own copies of the laminate and the materials say
// whether the 0 meant anything. (Apart from ./snapshot, which needs the
// stores that need this.)
import type { Snapshot } from "../generated/Snapshot";
import { lackingStrengths } from "../study/evaluate";

export function withoutUnknownReserve(snapshot: Snapshot): Snapshot {
  if (snapshot.key_figures.min_rf !== 0) return snapshot;
  const materials = Object.fromEntries(snapshot.materials.map((m) => [m.id, m]));
  if (lackingStrengths(snapshot.laminate, materials).length === 0) return snapshot;
  const { min_rf: _, ...known } = snapshot.key_figures;
  return { ...snapshot, key_figures: known };
}
