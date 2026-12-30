// The checks beside the strength of the plies, and the project's tests. What
// they come to is said by the same functions as in the line on their page.

import {
  bondedAnswer,
  boltedAnswer,
  checkTable,
  profileAnswer,
  proofState,
  sharesTable,
  strengthTable,
  tubeAnswer,
  wallTable,
  type ProofAnswer,
} from "../../../components/details/results";
import { translateDetail, type DetailKey, type DetailT } from "../../../i18n/details";
import { detailError, errorText, isIncomplete, noteText, plain } from "../../details/messages";
import type { TableModel } from "../../export/table";
import { METRIC_LABEL_KEYS, toMetric } from "../../failureMetric";
import type { DetailNote } from "../../generated/DetailNote";
import type { Quantity } from "../../generated/Quantity";
import { hasEndCaps } from "../../isTube";
import { formatSignificant } from "../../numberFormat";
import type { CollectedResults, LaminateResults } from "../collect";
import { calculationTitle, quantity, type ReportContext } from "../context";
import type { Block } from "../model";
import type { Proof, ProofId } from "../proofs";

const NAMES: Record<ProofId, DetailKey> = {
  boltedJoint: "joints.boltedJointModuleData.name",
  bondedJoint: "joints.bondedJointModuleData.name",
  profile: "profile.profileModuleData.name",
  notch: "notch.title",
  tube: "tube.name",
  corner: "corner.title",
};

const FASTENERS = {
  composite_bolted: "joints.in.fastener.composite.bolted",
  metal_bolted: "joints.in.fastener.metal.bolted",
  metal_riveted: "joints.in.fastener.metal.riveted",
} as const;

const STATES = {
  holds: "report.results.holds",
  fails: "report.results.fails",
} as const;

interface Said {
  /** Null where there is nothing to check, and the notes say why. */
  answer: ProofAnswer | null;
  /** What was chosen rather than entered as a number. */
  chosen: [string, string][];
  tables: TableModel[];
  notes: DetailNote[];
  scope?: string;
}

const translator = (ctx: ReportContext): DetailT => (key, params) => translateDetail(ctx.locale, key, params);

/** What is particular to each check; null without a result. */
function say(proof: Proof, t: DetailT, locale: ReportContext["locale"]): Said | null {
  const { other } = proof;
  const laminate = other === undefined ? null : (other ?? t("page.missingLaminate"));
  const same = t("report.proofs.sameLaminate");
  switch (proof.proof) {
    case "boltedJoint": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      const { partner, fastener } = proof.input;
      return {
        answer: boltedAnswer(result, t),
        chosen: [
          [t("joints.in.partnerType"), partner.kind === "plate" ? t("joints.in.partnerType.true") : (laminate ?? same)],
          [t("joints.in.fastener"), t(FASTENERS[fastener])],
        ],
        tables: [checkTable(result, t)],
        notes: result.notes,
      };
    }
    case "bondedJoint": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      const single = proof.input.joint_type === "single";
      return {
        answer: bondedAnswer(result, t),
        chosen: [
          [t("joints.in.type"), t(single ? "joints.in.type.single" : "joints.in.type.double")],
          ...(single ? [] : [[t("joints.in.laps"), laminate ?? same] as [string, string]]),
        ],
        tables: [],
        notes: result.notes,
        scope: t("bonded.scope"),
      };
    }
    case "profile": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      return {
        answer: profileAnswer(result, proof.input, t),
        chosen: [
          [t("profile.in.shape"), t(`profile.in.shape.${proof.input.shape}`)],
          [t("profile.in.flange"), laminate ?? same],
        ],
        tables: [wallTable(result, t)],
        notes: result.notes,
        scope: t("profile.scope"),
      };
    }
    case "notch": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      const unloaded = result.notes.some((note) => note.code === "no_load");
      return {
        answer: unloaded ? null : { reserve: result.reserve_factor, complete: true, detail: "" },
        chosen: [[t("notch.method"), t(`notch.method.${proof.input.notch!.method}`)]],
        tables: [],
        notes: result.notes,
      };
    }
    case "tube": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      return {
        answer: tubeAnswer(result, proof.input, t),
        chosen: [[t("tube.endCaps"), t(hasEndCaps(proof.input) ? "common.yes" : "common.no")]],
        tables: result.shares.length > 0 ? [sharesTable(result, t)] : [],
        notes: result.notes,
        scope: t("tube.scope"),
      };
    }
    case "corner": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      const unpulled = result.notes.some((note) => note.code === "corner_closing" || note.code === "corner_unloaded");
      const at =
        result.radius !== null && result.layer_number !== null ? { radius: formatSignificant(result.radius, 4, locale), nr: result.layer_number } : null;
      return {
        answer: unpulled ? null : { reserve: result.reserve_factor, complete: true, detail: at ? t("corner.where", at) : "" },
        chosen: [],
        tables: [],
        notes: result.notes,
      };
    }
  }
}

/** Every single value of a calculation, entered and calculated, in the units
 *  the core has them in - the raw data's first table, rounded. */
function valuesTable(quantities: readonly Quantity[], title: string, ctx: ReportContext): TableModel {
  return {
    title,
    columns: [
      { key: "name", label: ctx.t("raw.quantity") },
      { key: "symbol", label: ctx.t("rawData.symbol") },
      { key: "value", label: ctx.t("raw.value") },
      { key: "unit", label: ctx.t("raw.unit") },
    ],
    rows: quantities
      .filter((q) => q.axes.length === 0)
      .map(({ name, symbol, values: [value], unit }) => [
        name[ctx.locale],
        symbol,
        value === null ? null : typeof value === "number" ? formatSignificant(value, 5, ctx.locale) : value.replace("-", "−").replace("Infinity", "∞"),
        unit,
      ]),
  };
}

const failure = (error: string, what: string, ctx: ReportContext): Block => {
  const t = translator(ctx);
  const known = detailError(error);
  const message = errorText(known, { t, locale: ctx.locale });
  return {
    t: "paragraph",
    text: isIncomplete(known) ? `${t("line.incomplete", { what })}. ${message}` : ctx.t("report.error", { message }),
  };
};

const notesOf = (notes: readonly DetailNote[], ctx: ReportContext): Block[] =>
  notes.map((note) => ({ t: "paragraph", text: noteText(note, { t: translator(ctx), locale: ctx.locale }) }));

function proofBlocks(proof: Proof, ctx: ReportContext): Block[] {
  const t = translator(ctx);
  const what = t(NAMES[proof.proof]);
  const heading: Block = { t: "heading", level: 2, text: calculationTitle(what, proof.name) };
  if ("error" in proof.answer) return [heading, failure(proof.answer.error, what, ctx)];
  const said = say(proof, t, ctx.locale);
  if (!said) return [heading];
  const { answer, chosen, tables, notes, scope } = said;
  const rows: [string, string][] = [];
  if (answer) {
    const state = proofState(answer);
    const verdict =
      state === "unloaded" ? t("report.proofs.unloaded") : state === "unknown" ? t("report.proofs.incomplete") : ctx.t(STATES[state]);
    // Without a reserve factor the detail says what is missing for one.
    rows.push([t("report.proofs.verdict"), answer.reserve === null && answer.detail ? `${verdict} (${answer.detail})` : verdict]);
    if (answer.reserve !== null && state !== "unloaded") {
      const value = quantity(ctx, "reserveFactor", toMetric(answer.reserve, ctx.metric));
      rows.push([ctx.t("report.results.governing", { metric: ctx.t(METRIC_LABEL_KEYS[ctx.metric]) }), answer.detail ? `${value} (${answer.detail})` : value]);
    }
  }
  rows.push(...chosen.map(([label, value]): [string, string] => [plain(label), value]));
  return [
    heading,
    ...(rows.length > 0 ? [{ t: "keyValue" as const, rows }] : []),
    ...tables.map((table) => ({ t: "table" as const, table })),
    { t: "table", table: valuesTable(proof.answer.quantities, t("report.proofs.values"), ctx) },
    ...notesOf(notes, ctx),
    ...(scope ? [{ t: "paragraph" as const, text: scope, muted: true }] : []),
  ];
}

export function proofsSection(results: LaminateResults, ctx: ReportContext): Block[] {
  return results.proofs.flatMap((proof) => proofBlocks(proof, ctx));
}

export function testsSection({ tests }: CollectedResults, ctx: ReportContext): Block[] {
  const t = translator(ctx);
  return tests.flatMap(({ name, input, answer }): Block[] => {
    const heading: Block[] = name ? [{ t: "heading", level: 2, text: name }] : [];
    if ("error" in answer) return [...heading, failure(answer.error, ctx.t("testEvaluation.label"), ctx)];
    const { result, quantities } = answer;
    return [
      ...heading,
      { t: "table", table: strengthTable(result, input.unit, t) },
      { t: "table", table: valuesTable(quantities, t("report.proofs.values"), ctx) },
      ...notesOf(result.notes, ctx),
    ];
  });
}
