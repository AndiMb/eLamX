import { useAtomValue } from "jotai";
import { activeLoadCaseFamily, laminateConfigFamily, loadCasesOf } from "../store/laminateAtoms";
import { ResultsSection } from "./ResultsSection";
import { EquationPanel } from "./EquationPanel";
import { LoadCaseBar } from "./LoadCaseBar";
import { Fold } from "./details/Fold";
import { useT } from "../i18n";
import { lazyPage } from "../lib/lazyPage";

// Fetched when it is opened: most laminates have no transverse force.
const ShearSection = lazyPage(() => import("./details/ShearSection").then((m) => m.ShearSection), true);

// The content behind the "clt" entry in MODULE_REGISTRY - eLamX's
// "Berechnung". The failure criterion is set per ply (LaminatePage), its
// parameters per material (MaterialPage).
export function CltModuleContent({ laminateId }: { laminateId: string }) {
  const t = useT();
  const { transverse } = useAtomValue(activeLoadCaseFamily(laminateId));
  const cases = loadCasesOf(useAtomValue(laminateConfigFamily(laminateId)));
  return (
    <div className="module-stack">
      {/* With a single one there is nothing to choose; a second is added like
          any other calculation. */}
      {cases.length > 1 && <LoadCaseBar laminateId={laminateId} />}
      <EquationPanel laminateId={laminateId} />
      <ResultsSection laminateId={laminateId} />
      <Fold title={t("strength.shear")} used={transverse !== undefined}>
        <ShearSection laminateId={laminateId} />
      </Fold>
    </div>
  );
}
