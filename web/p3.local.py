exec(open('../rep.local.py').read())
rep('App.css',('.workbench-main:has(input[aria-invalid="true"]) :is(.module-results, .results-section) {','.content:has(input[aria-invalid="true"]) :is(.module-results, .module-stack > .panel ~ *) {'))
rep('App.tsx',('''          <div className="content mobile-content">
            <Pages />
          </div>''','''          <main className="content mobile-content">
            <Pages />
          </main>'''),('''        <div className="content">
          <Pages />
        </div>''','''        <main className="content">
          <Pages />
        </main>'''))
rep('components/ResultLine.tsx',('''export function ResultLine({
  tone,''','''export function ResultLine(props: ResultLineProps) {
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
  /** What this answer covers and what not; shown when opened. */
  scope: string;
  stale?: boolean;
}

function Line({
  tone,'''),('''  stale = false,
}: {
  tone: ResultTone;
  /** For a tone without a sign of its own. */
  icon?: LucideIcon;
  /** The answer in words, naming what it is about: "Festigkeit erfüllt". */
  verdict: string;
  values?: ReactNode;
  /** What governs, in words. Cut off where the line is too short. */
  detail?: string;
  /** What this answer covers and what not; shown when opened. */
  scope: string;
  stale?: boolean;
}) {''','''  stale = false,
}: ResultLineProps) {'''),('import { useId,','import { useAtomValue } from "jotai";\nimport { useId,'),('import { useT }','import { hasInvalidInputAtom } from "../store/inputAtoms";\nimport { useT }'))
rep('lib/layupClipboard.ts',('  | { kind: "skippedRows"; count: number }','  | { kind: "skippedRows"; count: number }\n  /** Not one number: the ply gets the thickness of its neighbour. */\n  | { kind: "thickness"; value: string }'),
('import { parseLocaleNumber } from','import { readNumber } from'),
('function fromTable(text: string): ParsedLayup','''/** An angle: with three digits behind it the separator is the decimal one, as
 *  the other reading would be thousands of degrees. */
function readAngle(text: string, locale: string): number | null {
  const read = readNumber(text, locale);
  if (read.ok) return read.value;
  const decimal = read.reason === "ambiguous" && read.readings[1] ? readNumber(read.readings[1], locale) : read;
  return decimal.ok ? decimal.value : null;
}

function fromTable(text: string, locale: string): ParsedLayup'''),
('parseLocaleNumber(rows[0][0] ?? "") === null','readAngle(rows[0][0] ?? "", locale) === null'),
('const angle = parseLocaleNumber(row[angleAt] ?? "")','const angle = readAngle(row[angleAt] ?? "", locale)'),
('''      const thickness = parseLocaleNumber(row[thicknessAt] ?? "");
      if (thickness !== null && thickness > 0) {
        ply.thickness = toCanonical("thickness", roles[thicknessAt].unit, thickness);
      }''','''      const text = row[thicknessAt] ?? "";
      const thickness = readNumber(text, locale);
      if (thickness.ok && thickness.value > 0) {
        ply.thickness = toCanonical("thickness", roles[thicknessAt].unit, thickness.value);
      } else if (text !== "" && !warnings.some((w) => w.kind === "thickness" && w.value === text)) {
        warnings.push({ kind: "thickness", value: text });
      }'''),
('parseClipboard({ html, text }: { html?: string; text?: string })','parseClipboard({ html, text, locale }: { html?: string; text?: string; locale: string })'),
('fromNotation(text) ?? fromTable(text)','fromNotation(text) ?? fromTable(text, locale)'),('return fromTable(text) ??','return fromTable(text, locale) ??'))
rep('components/PasteLayupDialog.tsx',('parseClipboard({ text }), [initial, text]','parseClipboard({ text, locale }), [initial, text, locale]'),('''      : t("paste.warning.unknownCriterion", { value: w.value });''','''      : t(w.kind === "thickness" ? "paste.warning.thickness" : "paste.warning.unknownCriterion", { value: w.value });'''))
rep('i18n/de.ts',('  "paste.warning.skippedRows"','  "paste.warning.thickness": "Lagendicke „{value}“ ist nicht eindeutig oder keine positive Zahl. Diese Lagen bekommen die Dicke der Nachbarlage.",\n  "paste.warning.skippedRows"'))
rep('i18n/en.ts',('  "paste.warning.skippedRows"','  "paste.warning.thickness": "Ply thickness “{value}” is ambiguous or not a positive number. These plies take the thickness of their neighbour.",\n  "paste.warning.skippedRows"'))
