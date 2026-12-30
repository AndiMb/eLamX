// The checks beside the strength of the plies, and the project's tests. What
// they come to is said by the same functions as in the line on their page.

import {
  bondedAnswer,
  boltedAnswer,
  checkTable,
  cornerAnswer,
  notchAnswer,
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
import {
  CUTOUT_QUANTITIES, CUTOUT_SIZES, cutoutExtremes, cutoutPeaks, EDGE_NOISE, isUnloaded, peakOf, type Extreme,
} from "../../cutoutExtremes";
import type { MessageKey } from "../../../i18n";
import type { TableModel } from "../../export/table";
import { METRIC_LABEL_KEYS, toMetric } from "../../failureMetric";
import type { DetailNote } from "../../generated/DetailNote";
import type { Quantity } from "../../generated/Quantity";
import { hasEndCaps } from "../../isTube";
import type { LaminateConfig } from "../../../store/laminateAtoms";
import { ENTERED_DIGITS, formatEntered, formatSignificant, formatSignificantBeside, isFiniteResult } from "../../numberFormat";
import { plyName } from "../../plyName";
import { symbolIn } from "../../rawSymbols";
import { cornerChange } from "../../springIn";
import { governingText } from "../../strengthText";
import { layerResultsTable } from "../../tables";
import { CUTOUT_SHAPES, RADIUS_TYPES, SPRING_IN_MODELS, type CutoutGeometryDto, type CutoutInputDto, type CutoutPointDto } from "../../types";
import type { CollectedResults, LaminateResults } from "../collect";
import { calculationTitle, enteredQuantity, quantity, type ReportContext } from "../context";
import type { Block } from "../model";
import type { Proof, ProofId, Wall } from "../proofs";

type Locale = ReportContext["locale"];

const NAMES: Record<ProofId, DetailKey | MessageKey> = {
  boltedJoint: "joints.boltedJointModuleData.name",
  bondedJoint: "joints.bondedJointModuleData.name",
  profile: "profile.profileModuleData.name",
  cutout: "module.cutout.label",
  notch: "notch.title",
  vessel: "module.pressureVessel.label",
  tube: "tube.name",
  springIn: "module.springIn.label",
  corner: "corner.title",
};

const FASTENERS = {
  composite_bolted: "joints.in.fastener.composite.bolted",
  metal_bolted: "joints.in.fastener.metal.bolted",
  metal_riveted: "joints.in.fastener.metal.riveted",
} as const;

/** Those whose raw data name every input and result one by one. */
const RAW_VALUES: ReadonlySet<ProofId> = new Set<ProofId>(["boltedJoint", "bondedJoint", "profile", "notch", "tube", "corner"]);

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
function say(proof: Proof, config: LaminateConfig, ctx: ReportContext): Said | null {
  const t = translator(ctx);
  const { locale } = ctx;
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
    case "cutout": {
      if ("error" in proof.answer) return null;
      const { input } = proof;
      const { points } = proof.answer.result;
      return {
        answer: null,
        chosen: [
          [t("strength.cutout.peak"), edgeLoad(points, input, t, locale)],
          [t("strength.cutout.shape"), t(CUTOUT_SHAPES.find((shape) => shape.id === input.geometry.shape)!.labelKey)],
          ...cutoutSizes(input.geometry, ctx),
          [t("report.cutout.loads"), appliedLoads(input, locale) || "–"],
        ],
        tables: isUnloaded(input) ? [] : edgeTable(points, t, locale),
        notes: [],
        scope: t("strength.cutout.scope"),
      };
    }
    case "notch": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      return {
        answer: notchAnswer(result),
        chosen: [[t("notch.method"), t(`notch.method.${proof.input.notch!.method}`)]],
        tables: [],
        notes: result.notes,
        scope: t("notch.scope"),
      };
    }
    case "vessel": {
      if ("error" in proof.answer || !proof.wall) return null;
      const { mean_radius, loads, strains } = proof.answer.result;
      const { input, wall } = proof;
      const flow = (value: number) => `${formatSignificant(value, 5, locale)} N/mm`;
      return {
        answer: wallAnswer(wall, config, t, locale),
        chosen: [
          [t("parts.vessel.pressure"), enteredQuantity(ctx, "stress", input.pressure)],
          [t("parts.vessel.radius"), `${enteredQuantity(ctx, "thickness", input.radius)} (${t(RADIUS_TYPES.find((r) => r.id === input.radius_type)!.labelKey)})`],
          [t("report.vessel.meanRadius"), quantity(ctx, "thickness", mean_radius)],
          [`nₓ (${t("vessel.axial")})`, flow(loads.n_x)],
          [`nᵧ (${t("vessel.hoop")})`, flow(loads.n_y)],
          [`ε ${t("parts.vessel.axialSub")}`, formatSignificant(strains.epsilon_x, 5, locale)],
          [`ε ${t("parts.vessel.radialSub")}`, formatSignificant(strains.epsilon_y, 5, locale)],
        ],
        tables: input.pressure === 0 ? [] : [layerResultsTable(wall.layers, { metric: ctx.metric, minOnly: true, t: ctx.t, locale })],
        notes: [],
        scope: t("parts.vessel.scope"),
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
    case "springIn": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      const { input } = proof;
      const known = isFiniteResult(result.delta_angle) && isFiniteResult(result.final_angle);
      const { change, inner } = cornerChange(result, ctx.t, locale);
      const { model } = input;
      const angle = (value: number) => `${formatSignificant(value, 4, locale)}°`;
      const chosen: [string, string][] = [[t("parts.springIn.change"), known ? change : t("strength.undetermined")]];
      if (known) chosen.push([t("parts.springIn.inner"), inner]);
      if (known && model.model === "enhanced_radford") {
        chosen.push([t("report.springIn.shares"), `${angle(result.thermal_angle)} / ${angle(result.chemical_angle)}`]);
      }
      chosen.push(
        [t("parts.springIn.model"), t(SPRING_IN_MODELS.find((m) => m.id === model.model)!.labelKey)],
        [t("parts.springIn.angle"), enteredQuantity(ctx, "angle", input.angle)],
        [t("parts.springIn.radius"), enteredQuantity(ctx, "thickness", input.radius)],
        [t("report.springIn.temperatures"), `${enteredQuantity(ctx, "temperature", input.base_temp)} / ${enteredQuantity(ctx, "temperature", input.hardening_temp)}`],
        [t("report.springIn.thickness"), enteredQuantity(ctx, "thermalExpansion", input.alphat_thick)],
        [t("springIn.alphaCircum"), quantity(ctx, "thermalExpansion", result.alpha_circumferential)],
        [t("parts.springIn.circum"), t(input.zero_deg_as_circum_dir ? "springIn.circumDirection.zero" : "springIn.circumDirection.ninety")],
      );
      if (model.model === "enhanced_radford") {
        const { eps_circumferential, eps_thickness } = model;
        chosen.push([t("report.springIn.shrinkage"), `${formatEntered(eps_circumferential, locale)} / ${formatEntered(eps_thickness, locale)}`]);
      }
      return { answer: null, chosen, tables: [], notes: [], scope: t("parts.springIn.scope") };
    }
    case "corner": {
      if ("error" in proof.answer) return null;
      const { result } = proof.answer;
      return { answer: cornerAnswer(result, t, locale), chosen: [], tables: [], notes: result.notes, scope: t("corner.scope") };
    }
  }
}

/** The plies of a vessel's wall as an answer; null without plies. */
function wallAnswer({ verdict, missing }: Wall, config: LaminateConfig, t: DetailT, locale: Locale): ProofAnswer | null {
  switch (verdict.state) {
    case "noPlies":
      return null;
    case "unloaded":
      return { reserve: null, complete: true, unloaded: true, detail: "" };
    case "missingStrengths":
      return { reserve: null, complete: false, detail: t("verdict.missingStrengths", { names: missing.join(", ") }) };
    // A vessel's wall has no transverse forces.
    case "noShear":
      return { reserve: null, complete: false, detail: t("strength.shear.none") };
    case "notANumber":
      return { reserve: null, complete: false, detail: verdict.layerNumbers.map((nr) => plyName(nr, config, t)).join(", ") };
    default:
      return { reserve: verdict.reserve, complete: true, detail: governingText(verdict, config, t, locale) };
  }
}

const SUBSCRIPTS: Record<string, string> = { x: "ₓ", y: "ᵧ", xy: "ₓᵧ" };
const symbol = ({ base, sub }: { base: string; sub: string }) => `${base}${SUBSCRIPTS[sub] ?? sub}`;

function edgeLoad(points: readonly CutoutPointDto[], input: CutoutInputDto, t: DetailT, locale: Locale): string {
  if (isUnloaded(input)) return t("report.cutout.unloaded");
  const peaks = cutoutPeaks(points, input);
  if (!peaks) return t("strength.undetermined");
  return peaks
    .map(({ quantity: q, peak }) => `${symbol(q)} = ${formatSignificant(peak.value, 5, locale)} ${q.unit} ${t("strength.cutout.peakAt", { angle: formatSignificant(peak.alpha, 4, locale) })}`)
    .join("; ");
}

const appliedLoads = (input: CutoutInputDto, locale: Locale) =>
  CUTOUT_QUANTITIES.flatMap((q) =>
    q.id !== "n_theta" && q.id !== "m_theta" && input[q.id] !== 0 ? [`${symbol(q)} = ${formatEntered(input[q.id], locale)} ${q.unit}`] : [],
  ).join("; ");

function cutoutSizes(geometry: CutoutGeometryDto, ctx: ReportContext): [string, string][] {
  const [a, b] = CUTOUT_SIZES[geometry.shape];
  const rows: [string, string][] = [[ctx.t(a), enteredQuantity(ctx, "thickness", geometry.a)]];
  if ("b" in geometry) rows.push([ctx.t(b), enteredQuantity(ctx, "thickness", geometry.b)]);
  return rows;
}

/** The extremes along the edge. One that is noise beside the others of its
 *  unit is the zero it stands for, and all zero says nothing. */
function edgeTable(points: readonly CutoutPointDto[], t: DetailT, locale: Locale): TableModel[] {
  const found = CUTOUT_QUANTITIES.map((q) => ({ q, extremes: cutoutExtremes(points, q.id) }));
  const largest = (unit: string) => Math.max(0, ...found.map(({ q, extremes }) => (q.unit === unit && extremes ? Math.abs(peakOf(extremes).value) : 0)));
  const rows = found.flatMap(({ q, extremes }): TableModel["rows"] => {
    const name = `${symbol(q)} [${q.unit}]`;
    if (!extremes) return [[name, t("strength.undetermined"), null, t("strength.undetermined"), null]];
    const noise = EDGE_NOISE * largest(q.unit);
    if (Math.abs(peakOf(extremes).value) <= noise) return [];
    const cells = ({ value, alpha }: Extreme) => [formatSignificant(Math.abs(value) <= noise ? 0 : value, 5, locale), `${formatSignificant(alpha, 4, locale)}°`];
    return [[name, ...cells(extremes.min), ...cells(extremes.max)]];
  });
  if (rows.length === 0) return [];
  return [
    {
      title: t("report.cutout.extremes"),
      columns: [
        { key: "quantity", label: t("report.cutout.quantity") },
        { key: "min", label: t("report.cutout.min") },
        { key: "min-at", label: t("report.cutout.at") },
        { key: "max", label: t("report.cutout.max") },
        { key: "max-at", label: t("report.cutout.at") },
      ],
      rows,
    },
  ];
}

/** The title over what is missing of the project's own calculations. */
export const othersTitle = (ctx: ReportContext) => translateDetail(ctx.locale, "report.others");

/** An input with the digits it was entered with. Not every one says that it
 *  is one, but a number of a few digits is no rounded result either. */
const singleValue = (id: string, symbol: string, value: number, locale: Locale) =>
  symbol === "RF" ? formatSignificantBeside(value, 1, 5, locale) : id.includes("input.") || Number(value.toPrecision(ENTERED_DIGITS)) === value ? formatEntered(value, locale) : formatSignificant(value, 5, locale);

/** Every single value of a calculation, entered and calculated, in the units
 *  the core has them in - the raw data's first table, rounded. */
function valuesTable(quantities: readonly Quantity[], title: string, ctx: ReportContext): TableModel {
  return {
    title,
    columns: [
      { key: "name", label: ctx.t("raw.quantity"), notation: true },
      { key: "symbol", label: ctx.t("rawData.symbol"), notation: true },
      { key: "value", label: ctx.t("raw.value") },
      { key: "unit", label: ctx.t("raw.unit") },
    ],
    rows: quantities
      .filter((q) => q.axes.length === 0)
      .map(({ id, name, symbol, values: [value], unit }) => [
        name[ctx.locale],
        symbolIn(symbol, ctx.locale),
        value === null ? null : typeof value === "number" ? singleValue(id, symbol, value, ctx.locale) : value.replace("-", "−").replace("Infinity", "∞"),
        unit.replace("^2", "²").replace("^3", "³"),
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

function proofBlocks(proof: Proof, config: LaminateConfig, ctx: ReportContext): Block[] {
  const t = translator(ctx);
  const what = t(NAMES[proof.proof]);
  const heading: Block = { t: "heading", level: 2, text: calculationTitle(what, proof.name) };
  // The rest of the checks answer with a code; this one has only its words.
  if (proof.proof === "springIn" && "error" in proof.answer && proof.answer.error.includes("symmetric laminate")) {
    return [heading, { t: "paragraph", text: ctx.t("report.error", { message: t("parts.springIn.unsymmetric") }) }];
  }
  if ("error" in proof.answer) return [heading, failure(proof.answer.error, what, ctx)];
  const said = say(proof, config, ctx);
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
  const values = valuesTable(proof.answer.quantities, t("report.proofs.values"), ctx);
  return [
    heading,
    ...(rows.length > 0 ? [{ t: "keyValue" as const, rows }] : []),
    ...tables.map((table) => ({ t: "table" as const, table })),
    // What the core has no single values of is all in the rows above.
    ...(RAW_VALUES.has(proof.proof) ? [{ t: "table" as const, table: values }] : []),
    ...notesOf(notes, ctx),
    ...(scope ? [{ t: "paragraph" as const, text: scope, muted: true }] : []),
  ];
}

/** What each of the checks comes to, for the overview; those without one, a
 *  spring-in angle for instance, are not in it. */
export function proofAnswers({ proofs, config }: LaminateResults, ctx: ReportContext): { name: string; answer: ProofAnswer }[] {
  const t = translator(ctx);
  return proofs.flatMap((proof) => {
    const answer = say(proof, config, ctx)?.answer;
    return answer ? [{ name: calculationTitle(t(NAMES[proof.proof]), proof.name), answer }] : [];
  });
}

export function proofsSection(results: LaminateResults, ctx: ReportContext): Block[] {
  return results.proofs.flatMap((proof) => proofBlocks(proof, results.config, ctx));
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
