import { useAtomValue } from "jotai";
import { FileText } from "lucide-react";
import { deckErrorFamily, deckStaleFamily, loadableDeckFamily, solverSettingsAtom } from "../store/exportAtoms";
import { SOLVERS } from "../lib/solvers";
import { ResultLine } from "./ResultLine";
import { useT } from "../i18n";

/** Nothing is calculated here, so there is no verdict - only what the file is
 *  and what it lacks. */
export function ExportSummary({ laminateId }: { laminateId: string }) {
  const t = useT();
  const { solver } = useAtomValue(solverSettingsAtom);
  const state = useAtomValue(loadableDeckFamily(laminateId));
  const error = useAtomValue(deckErrorFamily(laminateId));
  const stale = useAtomValue(deckStaleFamily(laminateId));

  const scope = t("parts.export.scope");
  if (error) return <ResultLine tone="fails" verdict={t("results.none")} detail={t("coreError.plain", { message: error })} scope={scope} />;
  if (state.state !== "hasData") return null;
  return (
    <ResultLine
      tone="neutral"
      icon={FileText}
      verdict={t("parts.export.ready", { solver: SOLVERS.find((s) => s.id === solver)?.label ?? solver })}
      detail={t("parts.export.note")}
      scope={scope}
      stale={stale}
    />
  );
}
