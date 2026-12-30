import type { ReactNode } from "react";
import { Info } from "./Info";
import "./CheckLine.css";

/** A checkbox on a line of its own, with an explanation where it needs one. */
export function CheckLine({
  label,
  checked,
  onChange,
  children,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  children?: ReactNode;
}) {
  return (
    <div className="check-line">
      <label>
        <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
        {label}
      </label>
      {children && <Info about={label}>{children}</Info>}
    </div>
  );
}
