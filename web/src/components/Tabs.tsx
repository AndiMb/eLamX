import type { ReactNode } from "react";

/** A row of switches for the parts of one card or page. `value: null` with
 *  `onChange(null)` allowed means "none open", for parts that are optional. */
export function Tabs<T extends string>({
  label,
  tabs,
  value,
  onChange,
}: {
  label: string;
  tabs: readonly { id: T; label: ReactNode }[];
  value: T | null;
  onChange: (id: T) => void;
}) {
  return (
    <div className="tabs" role="group" aria-label={label}>
      {tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          aria-pressed={value === tab.id}
          className={value === tab.id ? "tab active" : "tab"}
          onClick={() => onChange(tab.id)}
        >
          {tab.label}
        </button>
      ))}
    </div>
  );
}
