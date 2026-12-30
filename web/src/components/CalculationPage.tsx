import type { ReactNode } from "react";
import "./CalculationPage.css";

/** A calculation's page: what goes in on the left and standing, what comes out
 *  on the right - one under the other where there is no room. */
export function CalculationPage({ children }: { children: ReactNode }) {
  return <div className="module-split calc">{children}</div>;
}

/** The answers of a calculation, one line each, before any picture. */
export function ResultValues({ children }: { children: ReactNode }) {
  return <dl className="calc-values">{children}</dl>;
}

export function ResultValue({ label, note, children }: { label: ReactNode; note?: ReactNode; children: ReactNode }) {
  return (
    <div>
      <dt>{label}</dt>
      <dd>
        {children}
        {note && <small>{note}</small>}
      </dd>
    </div>
  );
}
