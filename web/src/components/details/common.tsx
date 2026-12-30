import type { ReactNode } from "react";
import { useAtomValue } from "jotai";
import { TriangleAlert } from "lucide-react";
import type { DetailNote } from "../../lib/generated/DetailNote";
import { detailError, errorText, isIncomplete, noteText } from "../../lib/details/messages";
import { formatEditable, formatNumber, parseLocaleNumber } from "../../lib/numberFormat";
import { CATEGORY_DEFINITIONS, unitLabel, type QuantityCategory } from "../../lib/units";
import { formatConfigFamily } from "../../store/formatAtoms";
import { useDetailT } from "../../i18n/details";
import { useLocale } from "../../i18n";
import { Info } from "../Info";
import { SignButton } from "../SignButton";
import { useEditBuffer } from "../useEditBuffer";
import "./details.css";

// What the pages of the details share: labels with an index, fields that may
// be empty, notes and errors by their code.

/** A label as eLamX writes it, `Zug F_tu`, with its index set as one. */
export function Label({ text }: { text: string }) {
  return (
    <span>
      {text.split(/([^\s/]+_[^\s/.]+)/).map((part, i) => {
        const at = part.indexOf("_");
        if (i % 2 === 0) return part;
        return (
          <span key={i}>
            {part.slice(0, at)}
            <sub>{part.slice(at + 1)}</sub>
          </span>
        );
      })}
    </span>
  );
}

export function Field({ label, className, children }: { label: string; className?: string; children: ReactNode }) {
  return (
    <label className={className}>
      <Label text={label} />
      {children}
    </label>
  );
}

/** A number or nothing: an empty field says "not known", which is something
 *  else than 0. `Quantity` and `SafeNumberInput` are for the others. */
export function OptionalNumber({
  value,
  onChange,
  category,
  unit,
  signed,
  "aria-label": ariaLabel,
}: {
  value: number | null;
  onChange: (value: number | null) => void;
  /** Shown and typed in the unit the user has chosen for it. */
  category?: QuantityCategory;
  /** For a quantity whose unit is no setting. */
  unit?: string;
  signed?: boolean;
  "aria-label"?: string;
}) {
  const t = useDetailT();
  const locale = useLocale();
  // The hook needs one; what it says is used only with a category.
  const format = useAtomValue(formatConfigFamily(category ?? "stress"));
  const chosen = category ? (CATEGORY_DEFINITIONS[category].units?.find((u) => u.id === format.unitId) ?? null) : null;
  // Nothing is "not a number" to the buffer, which keeps it apart from any other.
  const buffer = useEditBuffer(value ?? Number.NaN, (v) => {
    if (Number.isNaN(v)) return "";
    return category ? formatNumber(chosen ? chosen.fromCanonical(v) : v, format, locale) : formatEditable(v, locale);
  });
  const shownUnit = chosen ? unitLabel(chosen, t) : unit;
  return (
    <span className="quantity">
      {signed && <SignButton value={value ?? 0} onChange={(v) => value !== null && onChange(v)} />}
      <input
        type="text"
        inputMode="decimal"
        aria-label={ariaLabel}
        value={buffer.text}
        onFocus={buffer.onFocus}
        onChange={(e) => {
          const { value: text } = e.target;
          if (text.trim() === "") {
            buffer.onText(text, Number.NaN);
            onChange(null);
            return;
          }
          const typed = parseLocaleNumber(text);
          const canonical = typed !== null && chosen ? chosen.toCanonical(typed) : typed;
          buffer.onText(text, canonical);
          if (canonical !== null) onChange(canonical);
        }}
        onBlur={buffer.onBlur}
      />
      {shownUnit && <span className="quantity-unit">{shownUnit}</span>}
    </span>
  );
}

/** The explanations of several fields behind one question mark. */
export function Explained({ about, items, children }: { about: string; items: readonly (readonly [string, string])[]; children?: ReactNode }) {
  return (
    <div className="calc-note">
      {children ?? about}
      <Info about={about}>
        <dl className="details-tips">
          {items.map(([name, text]) => (
            <div key={name}>
              <dt>
                <Label text={name} />
              </dt>
              <dd>{text}</dd>
            </div>
          ))}
        </dl>
      </Info>
    </div>
  );
}

/** The notes that can change what a result is worth; they come first. */
const WARNINGS: readonly DetailNote["code"][] = [
  "missing",
  "narrow_plate",
  "off_axis_peak",
  "small_edge_distance",
  "small_pitch_width",
  "thick_part",
  "missing_strength",
  "thick_wall",
  "missing_stiffness",
  "missing_interlaminar_strength",
  "residual_stresses",
  "tight_corner",
  "thick_tube",
  "no_length",
  "very_few_values",
  "few_values",
  "equal_values",
  "equal_values_modified",
  "not_normal",
  "basis_not_positive",
  "high_fibre_volume",
];

export function Notes({ notes }: { notes: readonly DetailNote[] }) {
  const t = useDetailT();
  const locale = useLocale();
  if (notes.length === 0) return null;
  const lines = notes.map((note) => ({ warned: WARNINGS.includes(note.code), text: noteText(note, { t, locale }) }));
  return (
    <ul className="details-notes">
      {[...lines.filter((l) => l.warned), ...lines.filter((l) => !l.warned)].map(({ warned, text }) => (
        <li key={text} className={warned ? "warned" : undefined}>
          {warned && <TriangleAlert size={14} aria-hidden="true" />}
          <span>{text}</span>
        </li>
      ))}
    </ul>
  );
}

/** Why there is no result: a refusal, or only what is still to be entered. */
export function Failure({ thrown }: { thrown: string }) {
  const t = useDetailT();
  const locale = useLocale();
  const error = detailError(thrown);
  return <p className={isIncomplete(error) ? "hint details-incomplete" : "error"}>{errorText(error, { t, locale })}</p>;
}
