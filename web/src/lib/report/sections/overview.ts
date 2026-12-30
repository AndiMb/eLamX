// The first page's answer: every check of the report with its smallest reserve
// factor, before the pages they are derived on.

import { proofState, type ProofAnswer, type ProofState } from "../../../components/details/results";
import { translateDetail } from "../../../i18n/details";
import { METRIC_LABEL_KEYS, toMetric } from "../../failureMetric";
import type { CollectedResults } from "../collect";
import { calculationTitle, type ReportContext } from "../context";
import type { Block, SectionKind } from "../model";
import { deflectionAnswers } from "./plate";
import { proofAnswers } from "./proofs";
import { strengthAnswer } from "./results";

export function overviewSection({ laminates }: CollectedResults, wants: (kind: SectionKind) => boolean, ctx: ReportContext): Block[] {
  const { t, locale } = ctx;
  const states: Record<ProofState, string> = {
    holds: t("report.results.holds"),
    fails: t("report.results.fails"),
    unknown: translateDetail(locale, "report.proofs.incomplete"),
    unloaded: translateDetail(locale, "report.proofs.unloaded"),
  };
  const rows = laminates.flatMap((laminate) => {
    const checks: { name: string; answer: ProofAnswer }[] = [];
    if (wants("layerResults")) {
      for (const loadCase of laminate.cases) {
        checks.push({
          name: `${loadCase.loadCase.transverse ? translateDetail(locale, "shear.strength") : t("report.results.verdict")}, ${loadCase.loadCase.name}`,
          answer: strengthAnswer(loadCase, laminate.config, ctx),
        });
      }
    }
    if (wants("buckling")) {
      for (const { name, outcome } of laminate.buckling) {
        const reserve = "result" in outcome ? outcome.result.critical_factor : null;
        checks.push({
          name: calculationTitle(t("report.section.buckling"), name),
          answer: { reserve, complete: true, detail: reserve === null ? "" : t("buckling.loadFactor") },
        });
      }
    }
    if (wants("deformation")) checks.push(...deflectionAnswers(laminate, ctx));
    if (wants("proofs")) checks.push(...proofAnswers(laminate, ctx));
    return checks.map(({ name, answer }) => {
      const state = proofState(answer);
      const known = answer.reserve !== null && state !== "unloaded";
      return [laminate.config.name, name, known ? toMetric(answer.reserve!, ctx.metric) : null, states[state], answer.detail || null];
    });
  });
  if (rows.length === 0) return [];
  return [
    {
      t: "table",
      table: {
        title: t("report.overview.title"),
        columns: [
          { key: "laminate", label: t("report.compare.laminate") },
          { key: "check", label: t("report.overview.check") },
          { key: "rf", label: t(METRIC_LABEL_KEYS[ctx.metric]), category: "reserveFactor" },
          { key: "state", label: t("report.overview.state") },
          { key: "detail", label: t("report.overview.governing") },
        ],
        rows,
      },
    },
  ];
}
