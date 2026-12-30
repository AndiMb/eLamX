import type { ModuleType } from "../lib/moduleRegistry";
import { MODULE_VIEWS } from "../modules";

/**
 * The answer, always in sight: it replaces the "Berechnen" button. Every
 * change is calculated at once, and because this never scrolls away, the
 * effect of a change is seen where the change is made - on the layup page as
 * well as beside the loads. What it says is the module's own `Summary`.
 */
export function ResultBar({
  laminateId,
  moduleId,
  docked = false,
}: {
  laminateId: string;
  /** Null on the layup page, which shows the strength result. */
  moduleId: ModuleType | null;
  /** At the lower edge of the screen, above the bottom bar. */
  docked?: boolean;
}) {
  const view = MODULE_VIEWS[moduleId ?? "clt"];
  const Summary = view.scope === "laminate" ? view.Summary : undefined;
  if (!Summary) return null;
  return (
    <div className={docked ? "result-bar docked" : "result-bar"}>
      <Summary laminateId={laminateId} />
    </div>
  );
}
