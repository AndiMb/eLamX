import type { ReactNode } from "react";
import { ChevronRight } from "lucide-react";

/** Inputs a first calculation does without, folded away under their name. */
export function Expert({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details className="calc-expert">
      <summary>
        <ChevronRight size={14} aria-hidden="true" /> {title}
      </summary>
      <div className="calc-fields">{children}</div>
    </details>
  );
}
