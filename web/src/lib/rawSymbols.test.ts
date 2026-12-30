// The core writes one symbol per quantity; its index is a word of a language.
import { expect, it } from "vitest";
import { translate, type Locale } from "../i18n";
import type { Quantity } from "./generated/Quantity";
import { quantityTables } from "./rawTables";
import { labelIn, symbolIn } from "./rawSymbols";

it.each([
  ["τ_zul", "τ_zul", "τ_all"],
  ["σ_zul", "σ_zul", "σ_all"],
  // As the input form and the desktop version call them, in both languages.
  ["b_o", "b_1", "b_1"],
  ["b_u", "b_2", "b_2"],
  ["P_k", "P_k", "P_cr"],
  ["N_kl", "N_kl", "N_cl"],
  ["p_kl", "p_kl", "p_cl"],
  ["P_u", "P_u", "P_byp"],
  ["y_s, z_s", "y_s, z_s", "y_c, z_c"],
  ["ε_crit", "ε_zul", "ε_allow"],
  // An index that only looks like one of them.
  ["τ_s", "τ_s", "τ_s"],
  ["K_t", "K_t", "K_t"],
  ["RF", "RF", "RF"],
])("%s is %s in German and %s in English", (symbol, de, en) => {
  expect(symbolIn(symbol, "de")).toBe(de);
  expect(symbolIn(symbol, "en")).toBe(en);
});

it("the raw data page reads in its language and keeps its keys", () => {
  const name = { de: "Zulässige Schubspannung", en: "Allowable shear stress" };
  const axis = { name: { de: "Theorie", en: "Theory" }, labels: ["a", "b"] };
  const quantities = [
    { id: "input.allow_shear", symbol: "τ_zul", name, unit: "MPa", axes: [], values: [30] },
    { id: "n_classic", symbol: "N_kl", name, unit: "N/mm", axes: [axis], values: [1, 2] },
  ] as unknown as Quantity[];
  const tables = (locale: Locale) => quantityTables(quantities, { t: (key, params) => translate(locale, key, params), locale, names: {} });
  expect(tables("en")[0].rows[0][1]).toBe("τ_all");
  expect(tables("de")[0].rows[0][1]).toBe("τ_zul");
  expect(tables("en")[1].columns[1]).toEqual({ key: "n_classic", label: "N_cl [N/mm]" });
  expect(quantities[0].symbol).toBe("τ_zul");
});

it.each([
  ["inner", "innen"],
  ["outer", "außen"],
  ["layered", "lagenweise"],
  ["smeared", "verschmiert"],
  ["loaded", "belastet"],
  ["web_left", "Steg links"],
  ["top", "oben"],
  ["middle 23", "Mitte 23"],
  ["12 upper", "12 oben"],
  // No words of a language, and a name somebody gave.
  ["R∥t", "R∥t"],
  ["constructor", "constructor"],
  ["r", "r"],
])("the place %s is %s in German and stays in English", (label, de) => {
  expect(labelIn(label, "de")).toBe(de);
  expect(labelIn(label, "en")).toBe(label);
});

it("the axes of the raw data read in the language of the page and keep their keys", () => {
  const axis = (labels: string[]) => ({ name: { de: "Stelle", en: "Place" }, labels });
  const quantity = { id: "pv.sigma", symbol: "σ", name: { de: "Spannung", en: "Stress" }, unit: "MPa", axes: [axis(["layered", "smeared"]), axis(["inner", "outer"])], values: [1, 2, 3, 4] };
  const tables = (locale: Locale) => quantityTables([quantity] as unknown as Quantity[], { t: (key, params) => translate(locale, key, params), locale, names: {} });
  expect(tables("de")[0].columns.slice(1).map((c) => c.label)).toEqual(["innen", "außen"]);
  expect(tables("de")[0].rows.map((row) => row[0])).toEqual(["lagenweise", "verschmiert"]);
  expect(tables("en")[0].columns.slice(1).map((c) => c.label)).toEqual(["inner", "outer"]);
  expect(quantity.axes[1].labels).toEqual(["inner", "outer"]);
});
