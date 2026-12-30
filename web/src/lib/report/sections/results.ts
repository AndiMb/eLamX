// What the plies do under each load case, and in which order they give way.

import { markedLayerIndex, METRIC_LABEL_KEYS, PLACE_KEYS, toMetric } from "../../failureMetric";
import { sheetPlies } from "../../throughThicknessSheet";
import { checkName, criterionName } from "../../types";
import { criterionMatrixTable, hasCriterionMatrix, layerResultsTable, lpfPathTable, type LpfPathRow } from "../../tables";
import { criterionMatrixFormula, lastPlyFailureFormula, sheetFormula } from "../../formulas";
import { formatEntered, formatSignificant } from "../../numberFormat";
import { isNumber } from "../../chartPath";
import { calculationTitle, derivation, enteredLoads, quantity, type ReportContext } from "../context";
import { shearTable } from "../../details/shear";
import { hasLoadLevel } from "../../criteriaList";
import { worstMiddleNote } from "../../plyMiddles";
import { failedPlies } from "../../strengthVerdict";
import { governingText, shearIgnored } from "../../strengthText";
import { errorText, noteText } from "../../details/messages";
import { translateDetail, type DetailT } from "../../../i18n/details";
import { loadCasesOf, type LaminateConfig } from "../../../store/laminateAtoms";
import type { LaminateResults, LoadCaseResults } from "../collect";
import type { Block } from "../model";
import type { ProofAnswer } from "../../../components/details/results";

const VERDICT_KEYS = {
  holds: "report.results.holds",
  fails: "report.results.fails",
  unknown: "report.results.undetermined",
} as const;

/** Whether the load case holds and what governs it, in words and as the
 *  metric - see lib/strengthVerdict. */
function strengthRows(lc: LoadCaseResults, config: LaminateConfig, ctx: ReportContext): [string, string][] {
  const { t, locale } = ctx;
  const { verdict, clt } = lc;
  if (!verdict || !clt || verdict.state === "noPlies") return [];
  const title = lc.loadCase.transverse ? translateDetail(locale, "shear.strength") : t("report.results.verdict");
  const reserveLabel = t("report.results.governing", { metric: t(METRIC_LABEL_KEYS[ctx.metric]) });
  if (verdict.state === "unloaded") return [[title, translateDetail(locale, "report.proofs.unloaded")]];
  if (verdict.state !== "holds" && verdict.state !== "fails") {
    return [
      [title, t(VERDICT_KEYS.unknown)],
      [reserveLabel, t("strength.undetermined")],
    ];
  }
  const place =
    verdict.place === "shear"
      ? governingText(verdict, config, t, locale)
      : t("report.results.criticalPly", {
          nr: verdict.layerNumber,
          surface: t(PLACE_KEYS[verdict.place]),
          criterion: checkName(verdict.criterion, verdict.level, t, locale),
        });
  return [
    [reserveLabel, quantity(ctx, "reserveFactor", toMetric(verdict.reserve, ctx.metric))],
    [t("layerResults.critical"), place],
    [t("report.results.failedPlies"), `${failedPlies(clt)} / ${clt.layer_results.length}`],
    [title, t(VERDICT_KEYS[verdict.state])],
  ];
}

/** What a load case comes to, for the overview. */
export function strengthAnswer({ verdict }: LoadCaseResults, config: LaminateConfig, ctx: ReportContext): ProofAnswer {
  const unloaded = verdict?.state === "unloaded";
  if (verdict?.state !== "holds" && verdict?.state !== "fails") return { reserve: null, complete: false, detail: "", ...(unloaded ? { unloaded } : {}) };
  return { reserve: verdict.reserve, complete: true, detail: governingText(verdict, config, ctx.t, ctx.locale) };
}

/** The shear between the plies from the transverse forces of a load case. */
function shearBlocks({ clt, loadCase }: LoadCaseResults, ctx: ReportContext): Block[] {
  const { interlaminar: result, interlaminar_error: error } = clt ?? {};
  if (!result && !error) return [];
  const t: DetailT = (key, params) => translateDetail(ctx.locale, key, params);
  const context = { t, locale: ctx.locale };
  const blocks: Block[] = [{ t: "heading", level: 3, text: `${t("strength.shear")}, ${loadCase.name}` }];
  if (!result) {
    blocks.push({ t: "paragraph", text: t("report.error", { message: errorText(error!, context) }) });
    return blocks;
  }
  const input = loadCase.transverse ?? { q_x: 0, q_y: 0 };
  const number = (value: number) => `${formatSignificant(value, 4, ctx.locale)} N/mm`;
  const rows: [string, string][] = [["Qx, Qy", [input.q_x, input.q_y].map((q) => `${formatEntered(q, ctx.locale)} N/mm`).join(ctx.locale === "de" ? "; " : ", ")]];
  if (result.stiffness) {
    const [[h11, h12], [, h22]] = result.stiffness;
    rows.push(["H11, H22, H12", [h11, h22, h12].map(number).join(", ")]);
  }
  if (result.correction) rows.push(["k1, k2", result.correction.map((k) => formatSignificant(k, 4, ctx.locale)).join(", ")]);
  const angles = clt?.layer_contributions.map((ply) => ply.angle_deg) ?? [];
  blocks.push({ t: "keyValue", rows }, { t: "table", table: shearTable(result, angles, t) });
  for (const note of result.notes) blocks.push({ t: "paragraph", text: noteText(note, context) });
  return blocks;
}

function caseResults(lc: LoadCaseResults, config: LaminateConfig, ctx: ReportContext): Block[] {
  const { t } = ctx;
  const blocks: Block[] = [{ t: "heading", level: 2, text: t("report.results.title", { loadCase: lc.loadCase.name }) }];
  if (!lc.clt) {
    blocks.push({ t: "paragraph", text: t("report.error", { message: lc.error ?? "" }) });
    return blocks;
  }
  const layers = lc.clt.layer_results;
  const missing = lc.missingStrengths ?? [];
  const critical = markedLayerIndex(layers);
  const metricName = t(METRIC_LABEL_KEYS[ctx.metric]);
  if (missing.length > 0) {
    blocks.push({ t: "paragraph", text: t("verdict.missingStrengths", { names: missing.join(", ") }) });
  } else if (lc.verdict?.state === "missingStrengths") {
    blocks.push({ t: "paragraph", text: t("strength.shear.missing", { names: (lc.unjudged ?? []).join(", ") }) });
  }
  if (lc.verdict?.state === "notANumber") {
    blocks.push({ t: "paragraph", text: t("verdict.notANumber", { plies: lc.verdict.layerNumbers.join(", ") }) });
  }
  blocks.push({
    t: "paragraph",
    text: [t("strength.scope.middle"), lc.loadCase.transverse ? t("strength.scope.shear") : null].filter(Boolean).join(" "),
  });
  const middleNote = worstMiddleNote(layers, { t, metric: ctx.metric, format: (value) => quantity(ctx, "reserveFactor", value) });
  if (middleNote) blocks.push({ t: "paragraph", text: middleNote });
  const rows = strengthRows(lc, config, ctx);
  if (rows.length > 0) blocks.push({ t: "keyValue", rows });
  blocks.push({ t: "table", table: layerResultsTable(layers, { metric: ctx.metric, minOnly: false, t, locale: ctx.locale }) });
  if (hasCriterionMatrix(layers)) {
    blocks.push({ t: "table", table: criterionMatrixTable(layers, { metric: ctx.metric, t, locale: ctx.locale }) });
  }
  blocks.push(...shearBlocks(lc, ctx));
  if (critical >= 0) {
    blocks.push({
      t: "figure",
      // The chart's legend is outside its SVG on screen; here it is said in words.
      caption: `${t("report.figure.reserveFactor", { metric: metricName, loadCase: lc.loadCase.name })}. ${layers.some((l) => l.middle) ? `${t("strength.middleBar")} ` : ""}${t("report.figure.reserveFactorLegend")}`,
      widthMm: 150,
      request: { kind: "reserveFactor", layers, metric: ctx.metric },
    });
  }
  const plies = sheetPlies(lc.clt.layer_contributions, layers);
  blocks.push({
    t: "figure",
    caption: t("report.figure.sheet", { loadCase: lc.loadCase.name }),
    widthMm: 170,
    request: { kind: "sheet", plies, metric: ctx.metric, critical },
  });
  // The governing ply in its failure body: which way it left the body, and
  // how far - what the reserve factor alone does not say.
  const body = lc.failureBody;
  const governingPly = body ? layers[body.index] : undefined;
  if (body && governingPly && critical >= 0) {
    blocks.push({
      t: "figure",
      caption: `${t("report.figure.failureBody", {
        nr: governingPly.layer_number,
        criterion: criterionName(body.criterion, t),
        material: body.materialName,
        loadCase: lc.loadCase.name,
      })}${hasLoadLevel(config.layers) ? `. ${t("strength.fullLoadOnly")}` : ""}`,
      widthMm: 130,
      request: {
        kind: "failureBody",
        bodies: [{ key: body.criterion, patches: body.envelope.patches }],
        markers: [
          {
            stress: governingPly.sss_upper.stress,
            reserveFactor: governingPly.rr_upper.minimal_reserve_factor,
            label: t("common.top"),
          },
          ...(governingPly.middle
            ? [
                {
                  stress: governingPly.middle.sss.stress,
                  reserveFactor: governingPly.middle.rr.minimal_reserve_factor,
                  label: t("strength.middle.side"),
                },
              ]
            : []),
          {
            stress: governingPly.sss_lower.stress,
            reserveFactor: governingPly.rr_lower.minimal_reserve_factor,
            label: t("common.bottom"),
          },
        ],
      },
    });
  }
  const example = plies[Math.max(critical, 0)];
  blocks.push(
    ...derivation(
      ctx,
      criterionMatrixFormula(layers, ctx),
      example && isNumber(example.strain.global.upper[0])
        ? sheetFormula(
            {
              number: example.number,
              zExample: example.zUpper,
              epsilonX0: lc.clt.strains.epsilon_x,
              kappaX: lc.clt.strains.kappa_x,
              epsilonX: example.strain.global.upper[0],
            },
            ctx,
          )
        : null,
    ),
  );
  return blocks;
}

export function layerResultsSection(results: LaminateResults, ctx: ReportContext): Block[] {
  return results.cases.flatMap((lc) => caseResults(lc, results.config, ctx));
}

export function failureSequenceSection(results: LaminateResults, ctx: ReportContext): Block[] {
  const blocks = results.lastPlyFailure.flatMap((calculation) => failureSequence(results, calculation, ctx));
  if (blocks.length === 0) return blocks;
  const ignored = loadCasesOf(results.config).filter((c) => c.transverse);
  const notes = ignored.map((c) => shearIgnored(c, ctx.t, ctx.locale));
  if (hasLoadLevel(results.config.layers)) notes.push(ctx.t("strength.levels.ignored"));
  return [...blocks, ...notes.map((text): Block => ({ t: "paragraph", text }))];
}

function failureSequence(
  results: LaminateResults,
  { name, outcome, missing }: LaminateResults["lastPlyFailure"][number],
  ctx: ReportContext,
): Block[] {
  const { t, locale } = ctx;
  const blocks: Block[] = [{ t: "heading", level: 2, text: calculationTitle(t("lpf.sequence.title"), name) }];
  if ("error" in outcome) {
    blocks.push({ t: "paragraph", text: t("lpf.error", { message: outcome.error }) });
    return blocks;
  }
  if (missing.length > 0) {
    blocks.push({
      t: "paragraph",
      text: `${t("lpf.efLpf")}: ${t("strength.undetermined")}. ${t("verdict.missingStrengths", { names: missing.join(", ") })}`,
    });
    return blocks;
  }
  const r = outcome.result;
  const load = outcome.input.loads;
  const rf = (e: { reserve_factor: number } | null) => (e ? quantity(ctx, "reserveFactor", e.reserve_factor) : "–");
  blocks.push({
    t: "keyValue",
    rows: [
      [
        t("report.lpf.load"),
        enteredLoads(ctx, [["nx", load.n_x], ["ny", load.n_y], ["nxy", load.n_xy], ["mx", load.m_x], ["my", load.m_y], ["mxy", load.m_xy]]),
      ],
      [t("lpf.rfIff"), rf(r.first_matrix_failure)],
      [t("lpf.rfFf"), rf(r.first_fibre_failure)],
      [t("lpf.rfEpsilon"), rf(r.first_epsilon)],
      [t("lpf.efLpf"), rf(r.exceedance_factor)],
    ],
  });
  if (r.fibre_before_matrix_failure) blocks.push({ t: "paragraph", text: t("lpf.fibreBeforeMatrix") });
  const path: LpfPathRow[] = r.iterations.map((iteration, index) => ({
    index,
    layerNumber: iteration.layer_number,
    reserveFactor: iteration.reserve_factor,
    failureName: iteration.failure_name,
    failureType: iteration.failure_type,
    criterionId: iteration.criterion_id,
    matrixFailedCount: iteration.matrix_failed.filter(Boolean).length,
    fibreFailedCount: iteration.fibre_failed.filter(Boolean).length,
    plyCount: iteration.matrix_failed.length,
  }));
  // Without a finite factor there is nothing on the axis.
  if (path.some((p) => Number.isFinite(p.reserveFactor))) {
    const angles = results.base?.layer_contributions ?? [];
    blocks.push({
      t: "figure",
      caption: t("lpf.sequence.title"),
      widthMm: 165,
      request: {
        kind: "sequence",
        plies: Array.from({ length: path[0].plyCount }, (_, i) => ({
          number: i + 1,
          angle: angles.find((c) => c.layer_number === i + 1)?.angle_deg ?? 0,
        })),
        events: path.map((p) => ({
          step: p.index,
          layerNumber: p.layerNumber,
          rf: p.reserveFactor,
          type: p.failureType,
          failureName: p.failureName,
          criterion: p.criterionId,
        })),
        fpf: path[0].reserveFactor,
        lpf: r.exceedance_factor?.reserve_factor ?? null,
      },
    });
  }
  if (path.length > 0) blocks.push({ t: "table", table: lpfPathTable(path, t, locale) });
  blocks.push(...derivation(ctx, lastPlyFailureFormula(outcome.input.degradation_factor, r.iterations.length, ctx)));
  blocks.push({
    t: "paragraph",
    muted: true,
    text: t("report.lpf.degradation", { eta: formatSignificant(outcome.input.degradation_factor, 6, locale) }),
  });
  return blocks;
}
