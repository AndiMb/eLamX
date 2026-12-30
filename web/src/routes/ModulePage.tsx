import { useAtomValue } from "jotai";
import { Navigate, useParams } from "react-router-dom";
import { FieldOwner } from "../components/fieldOwner";
import { LaminateHeader } from "../components/LaminateHeader";
import { RawDataButton } from "../components/RawDataButton";
import { StartBanner } from "../components/StartBanner";
import { useOpenEntry } from "../components/useOpenEntry";
import { openableModule } from "../modules";
import { analysesOf, isAnalysisKind } from "../store/analysisAtoms";
import { laminateExistsFamily } from "../store/laminateAtoms";
import { useT } from "../i18n";

// The pages of all modules: what one shows is in ../modules/<id>.ts. An
// address of another scope is a wrong address, not a laminate without that
// module, and so is one of a module that has nothing to show yet.
export function ModulePage() {
  const t = useT();
  const { laminateId, moduleId } = useParams<{ laminateId: string; moduleId: string }>();
  const laminateExists = useAtomValue(laminateExistsFamily(laminateId ?? ""));

  const mod = openableModule("laminate", moduleId);
  const kind = mod?.definition.id ?? "clt";
  const calculations = useAtomValue(analysesOf(kind, laminateId ?? "")).length;
  const entry = useOpenEntry(kind, laminateId ?? "");
  if (!laminateId || !mod?.view.Content) return <p className="empty-note">{t("modules.unknown")}</p>;
  if (!laminateExists) return <Navigate to="/" replace />;
  // A bookmark, or the way back to a calculation that was deleted: it is added
  // on purpose, not by looking at its page.
  if (isAnalysisKind(kind) && calculations === 0) return <Navigate to={`/laminates/${laminateId}`} replace />;

  return (
    <>
      {/* Every page needs a level-one heading; here the visible hierarchy
          starts at the first panel's h2, and the header carries the
          laminate. So the module's own name is the h1, for anyone navigating
          by headings. */}
      <h1 className="visually-hidden">{t(mod.definition.labelKey)}</h1>
      {/* Above every module, not inside each one: the laminate is what all of
          them are about, and it must not disappear when one is opened. */}
      <LaminateHeader laminateId={laminateId} moduleId={mod.definition.id} />
      <StartBanner />
      <FieldOwner value={entry}>
        <mod.view.Content laminateId={laminateId} />
      </FieldOwner>
    </>
  );
}

/** The material-scope counterpart of ModulePage. */
export function MaterialModulePage() {
  const t = useT();
  const { materialId, moduleId } = useParams<{ materialId: string; moduleId: string }>();
  const mod = openableModule("material", moduleId);
  if (!materialId || !mod?.view.Content) return <p className="empty-note">{t("modules.unknown")}</p>;
  return (
    <>
      <h1 className="visually-hidden">{t(mod.definition.labelKey)}</h1>
      <RawDataButton moduleId={mod.definition.id} ownerId={materialId} />
      <mod.view.Content materialId={materialId} />
    </>
  );
}

/** The project-scope counterpart: no owner, just the module. */
export function ProjectModulePage() {
  const t = useT();
  const { moduleId } = useParams<{ moduleId: string }>();
  const mod = openableModule("project", moduleId);
  const entry = useOpenEntry(mod?.definition.id ?? "compare", "");
  if (!mod?.view.Content) return <p className="empty-note">{t("modules.unknown")}</p>;
  return (
    <>
      <RawDataButton moduleId={mod.definition.id} ownerId="" />
      <FieldOwner value={entry}>
        <mod.view.Content />
      </FieldOwner>
    </>
  );
}
