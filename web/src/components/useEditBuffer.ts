import { useState } from "react";
import { readNumber } from "../lib/numberFormat";

interface Edit {
  text: string;
  /** The value the text was last in step with. */
  value: number;
  /** Whether the field itself has sent a value since - the next change of
   *  the value is then its own echo, not someone else's edit. */
  sent: boolean;
  /** Whether the text was typed, and is not just the value written out. */
  typed: boolean;
  focused: boolean;
}

export type InputProblem =
  | { reason: "empty" | "notANumber" | "integer" }
  | { reason: "ambiguous"; readings: string[] }
  | { reason: "range"; min: number; max: number };

/** What may be typed into a field, in the unit of its value. */
export interface InputLimits {
  min?: number;
  max?: number;
  integer?: boolean;
}

/** The value a text stands for, or what is wrong with it. */
export function checkInput(
  text: string,
  locale: string,
  toValue: (typed: number) => number,
  { min = -Infinity, max = Infinity, integer = false }: InputLimits,
): { value: number } | InputProblem {
  const read = readNumber(text, locale);
  if (!read.ok) return read.reason === "ambiguous" ? { reason: read.reason, readings: read.readings } : { reason: read.reason };
  const value = toValue(read.value);
  if (value < min || value > max) return { reason: "range", min, max };
  if (integer && !Number.isInteger(value)) return { reason: "integer" };
  return { value };
}

/** A text on its way to a number: "-", "1e", nothing yet. */
const UNFINISHED = /^\s*[-+\u2212\u2013]?[.,]?\s*$|\de[-+\u2212\u2013]?$/i;

/**
 * The text of a number field while it is edited.
 *
 * The field keeps its own text while it is being typed into - "1," is not a
 * number yet, and forcing the value's formatting onto it mid-keystroke would
 * fight the typing. A text that is no number stays when the field is left,
 * with a word about it: put back silently, the old value would pass for what
 * was typed.
 *
 * But the value can also change from outside while the text is open - an
 * undo, a bulk edit - and then the text has to follow, or the field shows a
 * number the project no longer has and the next keystroke writes it back. A
 * change the field did not send itself is such an outside change.
 */
export function useEditBuffer(
  value: number,
  write: { editing: (value: number) => string; resting: (value: number) => string },
  check: (text: string) => { value: number } | InputProblem,
) {
  const [edit, setEdit] = useState<Edit | null>(null);
  const fresh = (): Edit => ({ text: write.editing(value), value, sent: false, typed: false, focused: true });

  let current = edit;
  if (edit && !Object.is(edit.value, value)) {
    // During render rather than in an effect, so the stale text is never
    // shown for a frame.
    if (edit.sent) current = { ...edit, value, sent: false };
    else current = edit.focused ? fresh() : null;
    setEdit(current);
  }

  const checked = current?.typed ? check(current.text) : null;
  const problem = checked && "reason" in checked ? checked : null;

  return {
    text: current?.text ?? write.resting(value),
    /** What is wrong with the text. */
    problem,
    /** Whether to say so: not while the text is still on its way. */
    explained: problem !== null && !(current?.focused && UNFINISHED.test(current.text)),
    onFocus: () => setEdit((prev) => (prev ? { ...prev, focused: true } : fresh())),
    /** Returns the value to pass on, or null. */
    onText: (text: string): number | null => {
      const next = check(text);
      const sent = "reason" in next ? null : next.value;
      setEdit((prev) => {
        const inStep = prev?.value ?? value;
        return {
          text,
          value: inStep,
          // Sending the value the project already has changes nothing, so no
          // echo will come back.
          sent: (sent !== null && !Object.is(sent, inStep)) || (prev?.sent ?? false),
          typed: true,
          focused: prev?.focused ?? false,
        };
      });
      return sent;
    },
    onBlur: () => setEdit((prev) => (prev?.typed && "reason" in check(prev.text) ? { ...prev, focused: false } : null)),
    /** Back to the value, which is written out in full. */
    restore: () => setEdit(fresh()),
  };
}
