import { useEffect } from "react";
import { atom, useAtom, useAtomValue, useSetAtom } from "jotai";
import { Navigate, useNavigate } from "react-router-dom";
import { Plus } from "lucide-react";
import { ProjectTree } from "../components/ProjectTree";
import { addLaminateAtom } from "../store/laminateAtoms";
import { materialsAtom } from "../store/materialsAtoms";
import { placeAtom, startedAtom } from "../store/workspaceAtoms";
import { MODULE_REGISTRY, modulePath } from "../lib/moduleRegistry";
import { useIsNarrow } from "../lib/useIsMobile";
import { useT } from "../i18n";

/** Whether this visit has been shown the example. For the visit only: the
 *  overview must stay reachable while the example's banner is still up. */
const exampleShownAtom = atom(false);

// "/" is the project's overview where there is no tree beside the page. Where
// there is one it would only say what the tree says, so it leads on to the
// work - as a first start does on every device.
export function IndexPage() {
  const t = useT();
  const navigate = useNavigate();
  const narrow = useIsNarrow();
  const place = useAtomValue(placeAtom);
  const started = useAtomValue(startedAtom);
  const materials = useAtomValue(materialsAtom);
  const addLaminate = useSetAtom(addLaminateAtom);
  const [exampleShown, setExampleShown] = useAtom(exampleShownAtom);

  // Set by leaving, not by arriving: set at once, it would show the overview
  // it is there to skip.
  useEffect(() => () => setExampleShown(true), [setExampleShown]);

  if (place && (!narrow || (!started && !exampleShown))) {
    return <Navigate to={modulePath(MODULE_REGISTRY[place.moduleId], place.laminateId)} replace />;
  }
  if (narrow) {
    return (
      <>
        <h1 className="visually-hidden">{t("tree.title")}</h1>
        <ProjectTree />
      </>
    );
  }
  return (
    <div className="empty-state">
      <p>{t("start.noLaminate")}</p>
      <button type="button" className="primary" onClick={() => navigate(`/laminates/${addLaminate(materials[0]?.id ?? "")}`)}>
        <Plus size={16} /> {t("laminate.add")}
      </button>
    </div>
  );
}
