// The smallest reserve factor of a load case at the head of its raw data. The
// core lists the places one by one; the one number out of them is the one the
// pages show, decided in the same place.
import { translate, type Locale } from "../i18n";
import type { Quantity } from "./generated/Quantity";
import type { RawData } from "./generated/RawData";
import { parseReserves } from "./reserve";
import { governingText } from "./strengthText";
import { reserveOf, strengthVerdict } from "./strengthVerdict";
import type { CltRequest, CltResponse } from "./types";

export function withSmallestReserve(raw: RawData): RawData {
  if (raw.method !== "compute_clt") return raw;
  const { materials, laminate } = raw.input as CltRequest;
  // Null stands for infinity and for "not known" in JSON.
  const verdict = strengthVerdict(parseReserves<CltResponse>(JSON.stringify(raw.result)), materials);
  if (verdict.state === "noPlies") return raw;
  const stack = { ...laminate, withMiddleLayer: laminate.with_middle_layer };
  const place = (locale: Locale) =>
    verdict.state === "holds" || verdict.state === "fails"
      ? `, ${governingText(verdict, stack, (key, params) => translate(locale, key, params), locale)}`
      : "";
  const smallest: Quantity = {
    id: "rf_min",
    symbol: "RF_min",
    name: { de: `Kleinster Reservefaktor${place("de")}`, en: `Smallest reserve factor${place("en")}` },
    unit: "",
    axes: [],
    values: [verdict.state === "unloaded" ? "Infinity" : (reserveOf(verdict) ?? "NaN")],
  };
  return { ...raw, quantities: [smallest, ...raw.quantities] };
}
