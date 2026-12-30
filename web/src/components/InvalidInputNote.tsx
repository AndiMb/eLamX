import { useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import { hasInvalidInputAtom } from "../store/inputAtoms";
import { useT } from "../i18n";

/** Where something is started that takes the values of the page: that one of
 *  them is not what stands in its field. */
export function InvalidInputNote() {
  const t = useT();
  return useAtomValue(hasInvalidInputAtom) ? (
    <p className="warning" role="status">
      <TriangleAlert size={14} aria-hidden="true" /> {t("input.check.scope")}
    </p>
  ) : null;
}
