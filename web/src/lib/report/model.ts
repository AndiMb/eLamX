// A report as data: what it says, in which order, and nothing about how it
// looks on a page.
//
// The builders (sections/*.ts) turn a project into this and the renderer
// (pdf/*.ts) turns this into a PDF. Keeping the two apart is what lets the
// builders be tested by their structure rather than by pixels, and what lets a
// second output - an HTML preview, a DOCX - be added without touching a
// builder. So nothing here knows about millimetres of a page except a figure's
// width, which is the one thing a builder has an opinion about.

import type { TableModel } from "../export/table";
import type { FailureMetric } from "../failureMetric";
import type { SheetPly } from "../throughThicknessSheet";
import type { AngleSweepResponse, FailureType, LayerResultDto } from "../types";
import type { LayerRow } from "../constants";
import type { SweepLayout } from "../study/sweep";
import type { PointResult, StudyOutput } from "../study/evaluate";
import type { PlateImageSpec } from "../plateScene/offscreen";
import type { PlateLegendSpec } from "../plateScene/assemble";
import type { FailureBodySurface, StressMarker } from "../canvas3d/failureBody";

/** What a figure shows, as the data of the view that draws it - every one a
 *  pure view with its data as props (P3.3). `plate` and `failureBody` are
 *  canvas views and come back as PNG; the rest are SVG. */
export type FigureRequest =
  | {
      kind: "stack";
      layers: Pick<LayerRow, "id" | "angle" | "thickness" | "materialId">[];
      symmetric: boolean;
      withMiddleLayer: boolean;
      materials: { id: string; name: string }[];
    }
  | { kind: "abdHeatmap"; abd: number[][] }
  | { kind: "polar"; sweep: AngleSweepResponse; keys: string[] }
  | { kind: "reserveFactor"; layers: LayerResultDto[]; metric: FailureMetric }
  | { kind: "sheet"; plies: SheetPly[]; metric: FailureMetric; critical: number }
  | {
      kind: "sequence";
      plies: { number: number; angle: number }[];
      events: { step: number; layerNumber: number; rf: number; type: FailureType; failureName: string; criterion: string }[];
      fpf: number;
      lpf: number | null;
    }
  | {
      kind: "sweep";
      layout: SweepLayout;
      points: (PointResult | undefined)[];
      output: StudyOutput;
      metric: FailureMetric;
    }
  | { kind: "plate"; plate: PlateImageSpec; legend: PlateLegendSpec }
  | { kind: "failureBody"; bodies: FailureBodySurface[]; markers: StressMarker[] };

/** A standalone SVG, as `chartToStandaloneSvg` returns it. */
export interface SvgFigure {
  source: string;
  /** Pixel size the chart was laid out at; its aspect ratio is kept. */
  width: number;
  height: number;
}

/** A bitmap, for what is drawn on a canvas (the 3D views). */
export interface PngFigure {
  bytes: Uint8Array;
  width: number;
  height: number;
}

export type Block =
  | { t: "heading"; level: 1 | 2 | 3; text: string }
  | { t: "paragraph"; text: string; muted?: boolean }
  /** Label and value per row - a property list, not a data table. */
  | { t: "keyValue"; rows: [string, string][] }
  /** Numbers stay numbers in the canonical unit; the renderer formats them
   *  as the screen does, in the user's unit and language. */
  | { t: "table"; table: TableModel }
  /** A drawing. A builder names what to draw (`request`); the figure host
   *  draws it and fills in `svg` or `png` before the renderer sees it. */
  | { t: "figure"; svg?: SvgFigure; png?: PngFigure; request?: FigureRequest; caption: string; widthMm: number }
  /** A set formula: the symbolic form and, where there are numbers to put in,
   *  the same with them. TeX, the same source the app shows with KaTeX. */
  | { t: "formula"; title: string; tex: string; substituted?: string; note?: string }
  | { t: "pageBreak" };

export interface ReportSection {
  /** Stable, e.g. `laminate:<id>:layerResults`; for tests and anchors. */
  id: string;
  title: string;
  blocks: Block[];
}

/** Everything the renderer needs besides the content: the header block, the
 *  running header and footer, and the words of the page furniture - the
 *  renderer has no catalog of its own. */
export interface ReportMeta {
  title: string;
  projectName: string;
  /** Already formatted for the report's language. */
  date: string;
  /** `0.2.0 (abc1234)`. */
  version: string;
  author: string;
  /** Rows of the header block under the title: laminate shorthand, criteria,
   *  load case, units, ... - labelled already. */
  header: [string, string][];
  /** Whether the cover carries lines for the author's and a reviewer's
   *  signature (O8). */
  signature: boolean;
  paper: "a4" | "letter";
  labels: ReportLabels;
}

export interface ReportLabels {
  contents: string;
  /** `Seite {page} von {pages}` with the two placeholders. */
  pageOf: string;
  figure: string;
  preparedBy: string;
  reviewedBy: string;
  signatureDate: string;
  signature: string;
  withValues: string;
}

export interface ReportDoc {
  meta: ReportMeta;
  sections: ReportSection[];
}

/** A saved choice of what a report contains, kept in the project file
 *  (`WebExtension.report_templates`). */
export interface ReportTemplate {
  name: string;
  /** Section kinds, in report order - see `SECTION_KINDS`. */
  sections: SectionKind[];
  /** Laminate ids; empty for all. */
  laminates: string[];
  /** `all` or only each laminate's active load case. */
  loadCases: "all" | "active";
  detail: "results" | "derivation";
  paper: "a4" | "letter";
  author: string;
  signature: boolean;
}

/** Every section a report can have, in the order it appears. */
export const SECTION_KINDS = [
  "materials",
  "laminate",
  "abd",
  "loadCases",
  "layerResults",
  "failureSequence",
  "buckling",
  "vibration",
  "deformation",
  "proofs",
  "testEvaluation",
  "comparison",
  "studies",
] as const;

export type SectionKind = (typeof SECTION_KINDS)[number];

/** The project-wide parts are chosen, not assumed: a comparison or a study is
 *  set up for a question, and not every report asks it. */
const CHOSEN: readonly SectionKind[] = ["comparison", "studies"];

/** What a report could have before templates said what they leave out. */
const FIRST_KINDS: readonly SectionKind[] = [
  "materials", "laminate", "abd", "loadCases", "layerResults", "failureSequence", "buckling", "vibration", "deformation", "comparison", "studies",
];

/** The parts a template leaves out; stored with it, so that a later part is
 *  told from one somebody ticked off. */
export const leftOutOf = (sections: readonly SectionKind[]): SectionKind[] => SECTION_KINDS.filter((kind) => !sections.includes(kind));

/** The parts of a stored template. One it does not know yet is in: a check
 *  must not be missing because the template is older than its part. */
export function storedSections(sections: readonly string[], leftOut: readonly string[] = FIRST_KINDS): SectionKind[] {
  return SECTION_KINDS.filter((kind) => sections.includes(kind) || (!leftOut.includes(kind) && !CHOSEN.includes(kind)));
}

export function defaultReportTemplate(): ReportTemplate {
  return {
    name: "",
    sections: SECTION_KINDS.filter((k) => !CHOSEN.includes(k)),
    laminates: [],
    // A result that is left out is easily taken for one that does not exist.
    loadCases: "all",
    detail: "results",
    paper: "a4",
    author: "",
    signature: false,
  };
}
