import { useState, type ReactNode } from "react";
import { ChevronRight } from "lucide-react";
import "./details.css";

/** A calculation beside the main one: closed until somebody wants it, open
 *  where it has been used. */
export function Fold({ title, note, used, children }: { title: string; note?: ReactNode; used: boolean; children: ReactNode }) {
  const [chosen, setChosen] = useState<boolean | null>(null);
  // Once open it stays so: "0" on the way to "0.5" must not close it under the
  // field that is being typed into.
  if (used && chosen === null) setChosen(true);
  const open = chosen ?? used;
  return (
    <section className="panel details-fold">
      <h2>
        <button type="button" aria-expanded={open} onClick={() => setChosen(!open)}>
          <ChevronRight size={16} aria-hidden="true" /> {title}
        </button>
      </h2>
      {!open && note}
      {open && <div className="details-fold-body">{children}</div>}
    </section>
  );
}
