import { useState, type ReactNode } from "react";
import { ChevronRight } from "lucide-react";
import "./details.css";

/** A calculation beside the main one: closed until somebody wants it, open
 *  where it has been used. */
export function Fold({ title, note, used, children }: { title: string; note?: ReactNode; used: boolean; children: ReactNode }) {
  const [chosen, setChosen] = useState<boolean | null>(null);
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
