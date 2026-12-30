import { useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import { shearIgnored } from "../lib/strengthText";
import { activeLoadCaseFamily } from "../store/laminateAtoms";
import { useLocale, useT } from "../i18n";

/** On the pages that look at the plies only: the open load case has transverse
 *  forces, and they are not in the result. */
export function ShearIgnored({ laminateId }: { laminateId: string }) {
  const t = useT();
  const locale = useLocale();
  const loadCase = useAtomValue(activeLoadCaseFamily(laminateId));
  if (!loadCase.transverse) return null;
  return (
    <p className="warning" role="status">
      <TriangleAlert size={14} aria-hidden="true" /> {shearIgnored(loadCase, t, locale)}
    </p>
  );
}
