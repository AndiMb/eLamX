import type { ReactNode } from "react";
import { CircleAlert, CircleHelp, TriangleAlert } from "lucide-react";
import type { MaterialCheck } from "../lib/materialChecks";
import { formatSignificant } from "../lib/numberFormat";
import type { QuantityCategory } from "../lib/units";
import { useLocale, useT } from "../i18n";
import { FieldScope } from "./Field";
import { Quantity } from "./Quantity";
import { QuantityDisplay } from "./QuantityDisplay";
import "./PropertyList.css";

// The values of a material as a property sheet: name, symbol, value, one per
// row, in the order of eLamX's own window. What is wrong with a value stands
// under it, and never keeps anybody from typing it.

export function PropertyList({ children }: { children: ReactNode }) {
  return <div className="property-list">{children}</div>;
}

export function Property({
  name,
  symbol,
  category,
  value,
  onChange,
  signed,
  check,
  model,
}: {
  name: string;
  symbol: ReactNode;
  category: QuantityCategory;
  value: number;
  /** Left out for a value that is computed: it is shown, not offered. */
  onChange?: (value: number) => void;
  signed?: boolean;
  check?: MaterialCheck;
  /** The choice of a micromechanical model for this value. */
  model?: ReactNode;
}) {
  return (
    <div className={check ? `property ${check.level}` : "property"}>
      {onChange ? (
        <PropertyRow name={name} symbol={symbol}>
          <Quantity category={category} value={value} onChange={onChange} signed={signed} />
        </PropertyRow>
      ) : (
        <div className="property-row">
          <span className="property-name">{name}</span>
          <span className="property-symbol">{symbol}</span>
          <span className="property-computed">
            <QuantityDisplay category={category} value={value} />
          </span>
        </div>
      )}
      {model}
      {check && <CheckText check={check} />}
    </div>
  );
}

/** Name, symbol and number field of one value. */
export function PropertyRow({ name, symbol, children }: { name: string; symbol: ReactNode; children: ReactNode }) {
  return (
    <FieldScope>
      {(id) => (
        <div className="property-row">
          <label className="property-name" htmlFor={id}>
            {name}
          </label>
          <span className="property-symbol">{symbol}</span>
          {children}
        </div>
      )}
    </FieldScope>
  );
}

export function CheckText({ check }: { check: MaterialCheck }) {
  const t = useT();
  const locale = useLocale();
  const Icon = check.level === "wrong" ? CircleAlert : check.level === "missing" ? CircleHelp : TriangleAlert;
  return (
    <p className={`property-check ${check.level}`}>
      <Icon size={14} aria-hidden="true" />
      {t(check.key, check.limit === undefined ? undefined : { limit: formatSignificant(check.limit, 3, locale) })}
    </p>
  );
}

/** How many values to look at, on top of the page: the marks themselves may
 *  be below the fold. */
export function CheckSummary({ checks }: { checks: readonly MaterialCheck[] }) {
  const t = useT();
  if (checks.length === 0) return null;
  const wrong = checks.some((c) => c.level === "wrong");
  return (
    <p className={wrong ? "property-summary wrong" : "property-summary"} role="status">
      <TriangleAlert size={16} aria-hidden="true" />
      <span>
        <strong>{t("materialPage.check.title", { count: checks.length })}</strong> {t("materialPage.check.intro")}
      </span>
    </p>
  );
}
