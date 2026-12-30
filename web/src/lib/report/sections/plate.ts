// The laminate as a plate: buckling, vibration, deflection - each only when
// the laminate is configured for it.

import { formatEntered, formatFixedBeside, formatScientific, formatSignificant, formatSignificantBeside } from "../../numberFormat";
import { bucklingModesTable, vibrationModesTable } from "../../tables";
import { bucklingFormula, deformationFormula, vibrationFormula } from "../../formulas";
import { calculationTitle, derivation, enteredLoads, enteredQuantity, quantity, type ReportContext } from "../context";
import type { LaminateResults } from "../collect";
import type { Block } from "../model";
import type { MessageKey } from "../../../i18n";
import type { BoundaryConditionId, StiffenerDto } from "../../types";
import { plyGeometryOf } from "../../plateScene/plyGeometry";
import { scaleBounds } from "../../plateScene/scale";
import { anchorFraction, legendTicks } from "../../plateScene/legend";
import type { PlateLegendSpec, PlateViewLoad } from "../../plateScene/assemble";
import { createQuantityFormatter } from "../../quantityFormat";
import type { ProofAnswer } from "../../../components/details/results";
import { deflectionVerdict } from "../../deflectionVerdict";
import { shearIgnored } from "../../strengthText";
import { loadCasesOf } from "../../../store/laminateAtoms";

interface PlateInput {
  length: number;
  width: number;
  bc_x: string;
  bc_y: string;
  m: number;
  n: number;
}

function plateRows(input: PlateInput, ctx: ReportContext): [string, string][] {
  const { t } = ctx;
  return [
    [t("report.plate.size"), `${enteredQuantity(ctx, "thickness", input.length)} × ${enteredQuantity(ctx, "thickness", input.width)}`],
    [t("buckling.bcX"), t(`buckling.bc.${input.bc_x}` as MessageKey)],
    [t("buckling.bcY"), t(`buckling.bc.${input.bc_y}` as MessageKey)],
    [t("report.plate.terms"), `${input.m} × ${input.n}`],
  ];
}

/** A mode shape's colour bar: a shape without a size, normalised to a peak
 *  of one - which the title and the caption say, since the picture looks
 *  exactly like a deflection in millimetres. No range line under the bar: on
 *  screen it is a sentence, and the caption carries it here. */
function modeLegend(title: string): PlateLegendSpec {
  return {
    title,
    unit: null,
    ticks: [
      { t: 0, text: "-1" },
      { t: 0.5, text: "0" },
      { t: 1, text: "+1" },
    ],
    anchor: 0.5,
    range: "",
    kind: "diverging",
  };
}

/** The plate as the module draws it, as a figure. The exaggeration is the
 *  module's default, and so is the camera. */
function plateFigure(
  results: LaminateResults,
  input: { length: number; width: number; bc_x: BoundaryConditionId; bc_y: BoundaryConditionId; stiffeners?: StiffenerDto[] },
  surface: number[][],
  options: { deflectionFraction: number; load?: PlateViewLoad; bounds?: [number, number]; legend: PlateLegendSpec; caption: string },
): Block {
  const plies = plyGeometryOf(results.base?.layer_contributions ?? null);
  return {
    t: "figure",
    caption: options.caption,
    widthMm: 165,
    request: {
      kind: "plate",
      plate: {
        surface,
        length: input.length,
        width: input.width,
        thickness: plies.thickness,
        plyBoundaries: plies.boundaries,
        plyAngles: plies.angles,
        deflectionFraction: options.deflectionFraction,
        bounds: options.bounds,
        bcX: input.bc_x,
        bcY: input.bc_y,
        load: options.load,
        stiffeners: input.stiffeners,
      },
      legend: options.legend,
    },
  };
}

export function bucklingSection(results: LaminateResults, ctx: ReportContext): Block[] {
  return results.buckling.flatMap((calculation) => bucklingBlocks(results, calculation, ctx));
}

function bucklingBlocks(results: LaminateResults, { name, outcome, shape }: LaminateResults["buckling"][number], ctx: ReportContext): Block[] {
  const { t, locale } = ctx;
  const blocks: Block[] = [{ t: "heading", level: 2, text: calculationTitle(t("report.section.buckling"), name) }];
  if ("error" in outcome) return [...blocks, { t: "paragraph", text: t("report.error", { message: outcome.error }) }];
  const { input, result } = outcome;
  const rows = plateRows(input, ctx);
  rows.push([t("report.buckling.load"), enteredLoads(ctx, [["nx", input.n_x], ["ny", input.n_y], ["nxy", input.n_xy]])]);
  rows.push([
    t("buckling.loadFactor"),
    result.critical_factor === null ? "–" : formatSignificantBeside(result.critical_factor, 1, 5, locale),
  ]);
  if (result.n_crit) {
    rows.push([
      t("report.buckling.nCrit"),
      result.n_crit.map((v, i) => `n${["x", "y", "xy"][i]},${t("buckling.crit")} = ${formatFixedBeside(v, [input.n_x, input.n_y, input.n_xy][i], 3, locale)}`).join(locale === "de" ? "; " : ", "),
    ]);
  }
  blocks.push({ t: "keyValue", rows });
  if (result.symmetry_warning) blocks.push({ t: "paragraph", text: t("buckling.symmetryWarning") });
  const eigenvalues = result.modes
    .map((m) => m.eigenvalue)
    .filter((v) => v >= 0 && Number.isFinite(v))
    .slice(0, 10);
  if (eigenvalues.length > 0) blocks.push({ t: "table", table: bucklingModesTable(eigenvalues, t) });
  if (shape && eigenvalues.length > 0) {
    blocks.push(
      plateFigure(results, input, shape, {
        deflectionFraction: 0.12,
        load: { kind: "inPlane", nx: input.n_x, ny: input.n_y, nxy: input.n_xy },
        legend: modeLegend(t("buckling.legend.title")),
        caption: t("report.figure.bucklingMode", { factor: formatSignificantBeside(eigenvalues[0], 1, 5, locale) }),
      }),
    );
  }
  if (result.critical_factor !== null) {
    blocks.push(...derivation(ctx, bucklingFormula(result.critical_factor, { m: input.m, n: input.n }, ctx)));
  }
  return blocks;
}

export function vibrationSection(results: LaminateResults, ctx: ReportContext): Block[] {
  return results.vibration.flatMap((calculation) => vibrationBlocks(results, calculation, ctx));
}

function vibrationBlocks(results: LaminateResults, { name, outcome, shape }: LaminateResults["vibration"][number], ctx: ReportContext): Block[] {
  const { t, locale } = ctx;
  const blocks: Block[] = [{ t: "heading", level: 2, text: calculationTitle(t("report.section.vibration"), name) }];
  if ("error" in outcome) return [...blocks, { t: "paragraph", text: t("report.error", { message: outcome.error }) }];
  const { input, result } = outcome;
  const rows = plateRows(input, ctx);
  rows.push([t("vibration.fundamental"), `${formatSignificant(result.fundamental_frequency, 5, locale)} Hz`]);
  blocks.push({ t: "keyValue", rows });
  const frequencies = result.modes.map((m) => m.frequency).slice(0, 10);
  if (frequencies.length > 1) blocks.push({ t: "table", table: vibrationModesTable(frequencies, t) });
  if (shape && frequencies.length > 0) {
    blocks.push(
      plateFigure(results, input, shape, {
        deflectionFraction: 0.12,
        legend: modeLegend(t("vibration.legend.title")),
        caption: t("report.figure.vibrationMode", { frequency: formatSignificant(frequencies[0], 5, locale) }),
      }),
    );
  }
  blocks.push(...derivation(ctx, vibrationFormula(result.fundamental_frequency, { m: input.m, n: input.n }, ctx)));
  return blocks;
}

/** Plates with an allowable deflection, as a reserve factor: the deflection
 *  grows with the load. */
export function deflectionAnswers(results: LaminateResults, ctx: ReportContext): { name: string; answer: ProofAnswer }[] {
  const { t } = ctx;
  return results.deformation.flatMap(({ name, outcome }) => {
    const limit = outcome.input.max_displacement_z;
    if (!(limit > 0)) return [];
    const verdict =
      "result" in outcome
        ? deflectionVerdict(outcome.input, {
            maxDeflection: outcome.result.max_deflection,
            minDeflection: outcome.result.min_deflection,
            symmetryWarning: outcome.result.symmetry_warning,
          })
        : { state: "unknown" as const };
    const answer: ProofAnswer = { reserve: null, complete: false, unloaded: verdict.state === "unloaded", detail: "" };
    if ("magnitude" in verdict) {
      answer.reserve = limit / verdict.magnitude;
      answer.complete = verdict.doubts.length === 0;
      answer.detail = [
        `|w|max = ${deflection(verdict.magnitude, limit, ctx)}`,
        t("plates.deflection.limit", { value: enteredQuantity(ctx, "thickness", limit) }),
        ...verdict.doubts.map((doubt) => t(`plates.deflection.reason.${doubt}`)),
      ].join(" · ");
    }
    return [{ name: calculationTitle(t("report.section.deformation"), name), answer }];
  });
}

export function deformationSection(results: LaminateResults, ctx: ReportContext): Block[] {
  const blocks = results.deformation.flatMap((calculation) => deformationBlocks(results, calculation, ctx));
  if (blocks.length === 0) return blocks;
  const ignored = loadCasesOf(results.config).filter((c) => c.transverse);
  return [...blocks, ...ignored.map((c): Block => ({ t: "paragraph", text: shearIgnored(c, ctx.t, ctx.locale) }))];
}

/** The deflection, never rounded onto a limit it exceeds. */
function deflection(value: number, limit: number, ctx: ReportContext): string {
  if (!(limit > 0) || !Number.isFinite(value)) return quantity(ctx, "thickness", value);
  const format = createQuantityFormatter("thickness", ctx.formats("thickness"), ctx.locale);
  return `${format.compact(value, Math.sign(value) * limit)} ${format.unit}`;
}

function deformationBlocks(results: LaminateResults, { name, outcome, shape }: LaminateResults["deformation"][number], ctx: ReportContext): Block[] {
  const { t, locale } = ctx;
  const blocks: Block[] = [{ t: "heading", level: 2, text: calculationTitle(t("report.section.deformation"), name) }];
  if ("error" in outcome) return [...blocks, { t: "paragraph", text: t("report.error", { message: outcome.error }) }];
  const { input, result } = outcome;
  const rows = plateRows(input, ctx);
  rows.push(
    [t("report.deformation.loads"), input.loads.map((l) => `${l.name}: ${formatEntered(l.force, locale)}`).join("; ") || "–"],
    [t("report.deformation.max"), deflection(result.max_deflection, input.max_displacement_z, ctx)],
    [
      t("deformation.maxAt"),
      `${formatScientific(result.max_at[0], 3, locale)} / ${formatScientific(result.max_at[1], 3, locale)}`,
    ],
  );
  if (input.max_displacement_z > 0) {
    rows.push([t("deformation.allowable"), enteredQuantity(ctx, "thickness", input.max_displacement_z)]);
  }
  blocks.push({ t: "keyValue", rows });
  if (result.symmetry_warning) blocks.push({ t: "paragraph", text: t("buckling.symmetryWarning") });
  if (shape) {
    // The deflection cannot carry holes - only a failure criterion refuses
    // to answer - so a null would be a bug in the core, drawn as flat.
    const surface = shape.values.map((row) => row.map((v) => v ?? 0));
    const bounds = scaleBounds("diverging", shape.min, shape.max);
    const format = createQuantityFormatter("thickness", ctx.formats("thickness"), locale);
    blocks.push(
      plateFigure(results, input, surface, {
        deflectionFraction: 0.15,
        load: { kind: "transverse", loads: input.loads },
        bounds,
        legend: {
          title: t("plateField.deflection"),
          unit: format.unit || null,
          ticks: legendTicks(bounds).map(({ t: at, value }) => ({ t: at, text: format.compact(value) })),
          anchor: anchorFraction("diverging", bounds),
          range: `${format.compact(shape.min)} … ${format.compact(shape.max)}`,
          kind: "diverging",
        },
        caption: t("report.figure.deflection"),
      }),
    );
  }
  blocks.push(...derivation(ctx, deformationFormula(result.max_deflection, { m: input.m, n: input.n }, ctx)));
  return blocks;
}
