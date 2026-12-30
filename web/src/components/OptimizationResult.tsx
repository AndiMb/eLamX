import { CircleCheck, CircleHelp, TriangleAlert, Wand2 } from "lucide-react";
import type { ReactNode } from "react";
import type { Candidate } from "../lib/generated/Candidate";
import type { OptimizationResponse } from "../lib/types";
import { METHODS } from "../lib/optimization/setup";
import { proofOf, type SearchOutcome } from "../lib/optimization/search";
import { shortStackNotation } from "../lib/angleStack";
import { formatFixed, formatSignificant } from "../lib/numberFormat";
import { CandidateTable } from "./CandidateTable";
import { Panel } from "./Panel";
import { QuantityDisplay } from "./QuantityDisplay";
import { useLocale, useT } from "../i18n";

// The answer of a search: the best stack found, then what is proven about it.
//
// The second half is one line for every method. `proofOf` turns a bound into
// "proven", "a gap of so much" or "not proven"; a method that gives a bound
// needs nothing here. "Optimal" is never written without one.

function Proof({ outcome }: { outcome: SearchOutcome }) {
  const t = useT();
  const locale = useLocale();
  const proof = proofOf(outcome);
  const symmetric = outcome.result?.symmetric;
  if (proof.state === "none") {
    return (
      <Line icon={<CircleHelp size={16} aria-hidden="true" />} label={t("comparison.opt.proof")}>
        {t("comparison.opt.proof.none")}
      </Line>
    );
  }
  const text =
    proof.state === "proven"
      ? t(symmetric ? "comparison.opt.proof.exhaustiveSymmetric" : "comparison.opt.proof.exhaustive")
      : t(symmetric ? "comparison.opt.proof.boundSymmetric" : "comparison.opt.proof.bound", {
          bound: formatSignificant(proof.bound, 4, locale),
          gap: formatFixed(proof.percent, 1, locale),
        });
  return (
    <Line className="ok" icon={<CircleCheck size={16} aria-hidden="true" />} label={t("comparison.opt.proof")}>
      {text}
    </Line>
  );
}

function Line({
  icon,
  label,
  className,
  children,
}: {
  icon: ReactNode;
  label?: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <p className={className ? `search-line ${className}` : "search-line"}>
      {icon}
      <span>
        {label && <strong>{label}: </strong>}
        {children}
      </span>
    </p>
  );
}

export function OptimizationResult({
  outcome,
  result,
  stale,
  cancelled,
  took,
  generations,
  density,
  onAdopt,
}: {
  outcome: SearchOutcome;
  result: OptimizationResponse;
  /** The form has been changed since. */
  stale: boolean;
  cancelled: boolean;
  took: number | undefined;
  generations: number;
  density: number;
  onAdopt: (stack: Pick<Candidate, "angles" | "symmetric">) => void;
}) {
  const t = useT();
  const locale = useLocale();
  // The core writes an infinite reserve as null.
  const loaded = Number.isFinite(result.min_reserve_factor ?? Infinity) && result.min_reserve_factor !== null;
  const warn = <TriangleAlert size={16} aria-hidden="true" />;

  return (
    <Panel className="search-result" title={t("comparison.opt.result")}>
      {stale && (
        <Line className="warn" icon={warn}>
          {t("comparison.opt.stale")}
        </Line>
      )}
      {cancelled && <p className="hint">{t("comparison.opt.cancelledWithBest")}</p>}
      <p className="search-stack">{shortStackNotation(result.angles, result.symmetric, false)}</p>
      <div className="stat-tiles">
        <div className="stat-tile">
          <span className="label">{t("optimization.thickness")}</span>
          <span className="value">
            <QuantityDisplay category="thickness" value={result.thickness} />
          </span>
        </div>
        <div className="stat-tile">
          <span className="label">{t("optimization.layers")}</span>
          <span className="value">{result.layer_count}</span>
        </div>
        <div className="stat-tile">
          <span className="label">{t("optimization.reserve")}</span>
          <span className="value">
            {loaded ? <QuantityDisplay category="reserveFactor" value={result.min_reserve_factor} /> : "–"}
          </span>
        </div>
        <div className="stat-tile">
          <span className="label">{t("comparison.opt.area")}</span>
          <span className="value">
            {density > 0 ? <QuantityDisplay category="arealMass" value={result.thickness * density} /> : "–"}
          </span>
        </div>
      </div>

      {!loaded && (
        <Line className="warn" icon={warn}>
          {t("comparison.opt.unloaded")}
        </Line>
      )}
      {loaded && result.min_reserve_factor < 1 && (
        <Line className="danger" icon={warn}>
          {t("comparison.opt.belowOne")}
        </Line>
      )}
      <Proof outcome={outcome} />
      {outcome.rules &&
        (outcome.rules.kept ? (
          <Line className="ok" icon={<CircleCheck size={16} aria-hidden="true" />}>
            {t("comparison.opt.rules.kept")}
          </Line>
        ) : (
          <Line className="warn" icon={warn}>
            {t("comparison.opt.rules.none", { count: outcome.rules.checked })}
          </Line>
        ))}

      <div className="button-row">
        <button type="button" className="btn-primary" onClick={() => onAdopt(result)}>
          <Wand2 size={16} aria-hidden="true" /> {t("optimization.adopt")}
        </button>
      </div>

      <p className="hint">
        {t("comparison.opt.evaluations", {
          checked: result.checked_laminates,
          seconds: formatSignificant((took ?? 0) / 1000, 2, locale),
        })}
        {result.last_improvement !== null &&
          result.last_improvement !== undefined &&
          outcome.setup.question !== "reserve" &&
          ` · ${t("optimization.lastImprovement", { generation: result.last_improvement, total: generations })}`}
      </p>
      {result.candidates.length > 1 ? (
        <CandidateTable candidates={result.candidates} density={density} onAdopt={onAdopt} />
      ) : (
        METHODS[outcome.optimizer].single &&
        outcome.setup.question !== "reserve" && <p className="hint">{t("optimization.candidates.sequential")}</p>
      )}
    </Panel>
  );
}
