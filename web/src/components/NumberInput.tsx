import { useContext, useId, useLayoutEffect, useRef, type ReactNode } from "react";
import { CircleAlert } from "lucide-react";
import { formatEditable } from "../lib/numberFormat";
import { useLocale, useT } from "../i18n";
import { useFieldId } from "./fieldId";
import { FieldOwner } from "./fieldOwner";
import { SignButton } from "./SignButton";
import { checkInput, useEditBuffer, type InputLimits } from "./useEditBuffer";
import { useReportInvalid } from "./useReportInvalid";

interface FieldProps extends InputLimits {
  className?: string;
  /** The value may be negative: a touch device gets a key for the sign. */
  signed?: boolean;
  /** Required wherever the field stands in no `Field` - a cell in a table is
   *  named by its column header for a sighted reader and by nothing at all
   *  for a screen reader. */
  "aria-label"?: string;
}

/** With `optional` the field may be empty, which says "not known" (null) and
 *  is something else than 0; without, an empty field is an unfinished one. */
export type NumberInputProps = FieldProps &
  (
    | { optional?: false; value: number; onChange: (value: number) => void }
    | { optional: true; value: number | null; onChange: (value: number | null) => void }
  );

const identity = (value: number) => value;
/** Unit conversion leaves a remainder in the last digits; nobody typed it. */
const tidy = (value: number) => (Number.isFinite(value) ? Number(value.toPrecision(14)) : value);

/**
 * The one number field behind `Quantity` and `SafeNumberInput`.
 *
 * Always <input type="text" inputMode="decimal"> - never type="number": mobile
 * browsers blank a number input on invalid intermediate states ("-", a bare
 * ",", mid-exponent), which under live recompute would silently zero out a
 * value mid-keystroke. While a text is not one number the value from before
 * the typing holds; the field says what is wrong, and no result line gives a
 * verdict until it is put right. Escape brings that value back.
 */
export function NumberInput({
  value: given,
  onChange: pass,
  optional = false,
  className,
  signed = false,
  min,
  max,
  integer,
  "aria-label": ariaLabel,
  unit,
  framed = signed || unit !== undefined,
  toDisplay = identity,
  fromDisplay = identity,
  resting,
}: NumberInputProps & {
  unit?: ReactNode;
  framed?: boolean;
  toDisplay?: (value: number) => number;
  fromDisplay?: (typed: number) => number;
  /** How the value reads while nobody edits it; else with all its digits. */
  resting?: (value: number) => string;
}) {
  const t = useT();
  const locale = useLocale();
  const id = useFieldId();
  const problemId = useId();
  // Nothing is NaN in here: a value like any other to the buffer, and equal
  // to none a text can stand for.
  const value = given ?? Number.NaN;
  const onChange = (next: number) => (pass as (value: number | null) => void)(Number.isNaN(next) ? null : next);
  const editing = (v: number) => (optional && Number.isNaN(v) ? "" : formatEditable(tidy(toDisplay(v)), locale));
  const atRest = (v: number) => (optional && Number.isNaN(v) ? "" : (resting ?? editing)(v));
  const buffer = useEditBuffer(value, { editing, resting: atRest }, (text) =>
    optional && text.trim() === "" ? { value: Number.NaN } : checkInput(text, locale, fromDisplay, { min, max, integer }),
    useContext(FieldOwner),
  );
  const { problem } = buffer;

  const invalid = problem !== null;
  useReportInvalid(invalid);

  // Entering the field selects all of it, however it is entered, so that what
  // is typed replaces the number. The browser's own selection does not last:
  // the text changes with the focus (all digits instead of the rounded ones),
  // and a press puts the caret where it was.
  const element = useRef<HTMLInputElement>(null);
  const entering = useRef(false);
  const pressedIn = useRef(false);
  useLayoutEffect(() => {
    if (!entering.current) return;
    entering.current = false;
    element.current?.select();
  });

  const change = (text: string) => {
    const next = buffer.onText(text);
    if (next !== null) onChange(next);
  };
  const turnSign = () => {
    // A text that is no number yet has its own sign: "-" before "1.000".
    if (invalid) change(/^\s*[-\u2212\u2013]/.test(buffer.text) ? buffer.text.replace(/[-\u2212\u2013]/, "") : `-${buffer.text.trim()}`);
    else if (value !== 0 && !Number.isNaN(value)) onChange(-value);
  };

  const input = (
    <input
      ref={element}
      type="text"
      inputMode="decimal"
      id={id}
      className={className}
      aria-label={ariaLabel}
      aria-invalid={invalid || undefined}
      aria-describedby={buffer.explained ? problemId : undefined}
      value={buffer.text}
      onFocus={() => {
        // Not when only the window comes back: the text is half typed.
        entering.current = !buffer.editing;
        buffer.onFocus();
      }}
      onPointerDown={(e) => {
        pressedIn.current = document.activeElement !== e.currentTarget;
      }}
      onMouseUp={(e) => {
        // Safari puts the caret where a selected text is let go of.
        if (pressedIn.current) e.preventDefault();
      }}
      onClick={(e) => {
        const { selectionStart, selectionEnd } = e.currentTarget;
        // Part of the number marked by dragging stays marked.
        if (pressedIn.current && selectionStart === selectionEnd) e.currentTarget.select();
        pressedIn.current = false;
      }}
      onChange={(e) => change(e.target.value)}
      onBlur={(e) => {
        // Another window has the focus; here nobody has left the field.
        if (document.activeElement !== e.currentTarget) buffer.onBlur();
      }}
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !buffer.typed) return;
        e.preventDefault();
        // Selected as on entering: what is typed next replaces it.
        entering.current = true;
        const before = buffer.restore();
        if (!Object.is(before, value)) onChange(before);
      }}
    />
  );
  return (
    <>
      {framed ? (
        <span className="quantity">
          {signed && <SignButton onPress={turnSign} />}
          {input}
          {unit && <span className="quantity-unit">{unit}</span>}
        </span>
      ) : (
        input
      )}
      {buffer.explained && problem && (
        <span id={problemId} className="input-problem" role="alert">
          <CircleAlert size={14} aria-hidden="true" />
          {problem.reason === "ambiguous"
            ? t(problem.readings.length > 1 ? "input.ambiguous" : "input.grouped", { a: problem.readings[0], b: problem.readings[1] ?? "" })
            : problem.reason === "range"
              ? problem.max === Infinity
                ? t("input.atLeast", { min: editing(problem.min) })
                : t("input.range", { min: editing(problem.min), max: editing(problem.max) })
              : t(`input.${problem.reason}`)}
        </span>
      )}
    </>
  );
}
