import { useAtomValue } from "jotai";
import { useId, useState, type ReactNode } from "react";
import { Check, ChevronDown, CircleHelp, LoaderCircle, TriangleAlert, type LucideIcon } from "lucide-react";
import { hasInvalidInputAtom } from "../store/inputAtoms";
import { Info } from "./Info";
import { useT } from "../i18n";

export type ResultTone = "holds" | "fails" | "unknown" | "neutral";

const ICONS: Partial<Record<ResultTone, LucideIcon>> = { holds: Check, fails: TriangleAlert, unknown: CircleHelp };

/**
 * One calculation's answer in one line - what a module's `Summary` returns.
 *
 * Pressing the line opens it: where it is too narrow for the governing mode,
 * the whole text is one tap away, and with it what was checked and what was
 * not. While a new result is on its way (`stale`) it makes no statement: the
 * old numbers stay, quieter, so that nothing jumps, but no verdict.
 */
export function ResultLine(props: ResultLineProps) {
  const t = useT();
  // One place for every module: what is calculated belongs to the last valid
  // number, and a green line beside a red field would vouch for the red one.
  const invalid = useAtomValue(hasInvalidInputAtom);
  return invalid ? <Line tone="unknown" verdict={t("input.check")} scope={t("input.check.scope")} /> : <Line {...props} />;
}

interface ResultLineProps {
  tone: ResultTone;
  /** For a tone without a sign of its own. */
  icon?: LucideIcon;
  /** The answer in words, naming what it is about: "Festigkeit erfüllt". */
  verdict: string;
  values?: ReactNode;
  /** What governs, in words. Cut off where the line is too short. */
  detail?: string;
  /** What the numbers in it mean; behind a question mark, and when opened. */
  about?: string;
  /** What this answer covers and what not; shown when opened. */
  scope: string;
  stale?: boolean;
}

function Line({
  tone,
  icon,
  verdict,
  values,
  detail,
  about,
  scope,
  stale = false,
}: ResultLineProps) {
  const t = useT();
  const id = useId();
  const [open, setOpen] = useState(false);
  const Icon = icon ?? ICONS[tone];
  return (
    <>
      <button
        type="button"
        className={stale ? "result-line stale" : "result-line"}
        aria-expanded={open}
        aria-controls={id}
        title={t("verdict.more")}
        onClick={() => setOpen((v) => !v)}
      >
        <span className="result-answer" role="status" aria-busy={stale}>
          <span className={`result-verdict ${tone}`}>
            {Icon && <Icon size={16} aria-hidden="true" />} {verdict}
          </span>
          {stale && (
            <span className="result-computing">
              <LoaderCircle size={14} aria-hidden="true" /> {t("results.computing")}
            </span>
          )}
        </span>
        {values}
        {detail && <span className="result-detail">{detail}</span>}
        <ChevronDown size={16} className="result-more" aria-hidden="true" />
      </button>
      <div id={id} className="result-full" hidden={!open}>
        {detail && <p>{detail}</p>}
        {about && <p>{about}</p>}
        <p>{scope}</p>
      </div>
      {about && (
        <Info about={t("metric.about")}>
          <p>{about}</p>
        </Info>
      )}
    </>
  );
}
