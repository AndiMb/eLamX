import { useState, type ReactNode } from "react";
import type { StiffenerDto } from "../lib/types";
import { StiffenerPanel } from "./StiffenerPanel";
import { Tabs } from "./Tabs";
import { useT } from "../i18n";

/** The input of a plate analysis in eLamX's two tabs, "Allgemein" and
 *  "Versteifung". */
export function PlateTabs({
  label,
  input,
  onStiffeners,
  mass = false,
  children,
}: {
  label: string;
  input: { stiffeners: StiffenerDto[]; length: number; width: number };
  onStiffeners: (stiffeners: StiffenerDto[]) => void;
  /** Whether the analysis uses the stiffeners' mass. */
  mass?: boolean;
  children: ReactNode;
}) {
  const t = useT();
  const [tab, setTab] = useState<"general" | "stiffener">("general");
  const count = input.stiffeners.length;
  return (
    <section className="panel module-input">
      <Tabs
        label={label}
        tabs={[
          { id: "general", label: t("plate.tab.general") },
          { id: "stiffener", label: count > 0 ? `${t("plate.tab.stiffener")} (${count})` : t("plate.tab.stiffener") },
        ]}
        value={tab}
        onChange={setTab}
      />
      {tab === "general" ? (
        <div className="calc-fields">{children}</div>
      ) : (
        <StiffenerPanel stiffeners={input.stiffeners} onChange={onStiffeners} length={input.length} width={input.width} mass={mass} />
      )}
    </section>
  );
}
