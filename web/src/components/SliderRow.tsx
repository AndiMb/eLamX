import { useId, useRef } from "react";
import { Info } from "./Info";
import { SafeNumberInput } from "./SafeNumberInput";
import "./SliderRow.css";

/**
 * A number to play with: a slider for the finger, a field for the exact value.
 *
 * `dragging` tells the caller that more is to come, so that it can work roughly
 * until the slider is let go (`onRelease`). What is typed is kept within the
 * limits when it is taken over.
 */
export function SliderRow({
  label,
  unit,
  info,
  value,
  minimum,
  maximum,
  step = 1,
  onChange,
  onRelease,
}: {
  label: string;
  unit?: string;
  info?: string;
  value: number;
  minimum: number;
  maximum: number;
  step?: number;
  onChange: (value: number, dragging: boolean) => void;
  onRelease?: () => void;
}) {
  const id = useId();
  const held = useRef(false);
  const release = () => {
    if (!held.current) return;
    held.current = false;
    onRelease?.();
  };
  const share = maximum > minimum ? (100 * (value - minimum)) / (maximum - minimum) : 0;
  return (
    <div className="slider-row">
      <span className="slider-label">
        <label htmlFor={id}>{label}</label>
        {info && (
          <Info about={label}>
            <p>{info}</p>
          </Info>
        )}
      </span>
      <input
        id={id}
        type="range"
        min={minimum}
        max={maximum}
        step={step}
        value={value}
        style={{ "--share": `${Math.min(100, Math.max(0, share))}%` } as React.CSSProperties}
        onPointerDown={() => (held.current = true)}
        onPointerUp={release}
        onPointerCancel={release}
        onLostPointerCapture={release}
        onChange={(e) => onChange(Number(e.target.value), held.current)}
      />
      <SafeNumberInput
        value={value}
        signed={minimum < 0}
        unit={unit ?? ""}
        aria-label={label}
        onChange={(v) => onChange(Math.min(maximum, Math.max(minimum, v)), false)}
      />
    </div>
  );
}
