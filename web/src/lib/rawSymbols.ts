// The core gives every quantity one symbol, for both languages. Most indices
// are the same in both; these are words of one. Only what is shown goes
// through here - in the raw data's own files the symbol stays as it is.
import type { Locale } from "../i18n";

/** As the input forms call them, or as English texts do. */
const SHOWN: Record<string, Record<Locale, string>> = {
  τ_zul: { de: "τ_zul", en: "τ_all" },
  σ_zul: { de: "σ_zul", en: "σ_all" },
  ε_crit: { de: "ε_zul", en: "ε_allow" },
  b_o: { de: "b_1", en: "b_1" },
  b_u: { de: "b_2", en: "b_2" },
  P_u: { de: "P_u", en: "P_byp" },
  P_k: { de: "P_k", en: "P_cr" },
  N_kl: { de: "N_kl", en: "N_cl" },
  p_kl: { de: "p_kl", en: "p_cl" },
  "y_s, z_s": { de: "y_s, z_s", en: "y_c, z_c" },
};

export const symbolIn = (symbol: string, locale: Locale): string => SHOWN[symbol]?.[locale] ?? symbol;

/** The places and parts along an axis are keys, and those are English. */
const LABELS_DE = new Map(
  Object.entries({
    inner: "innen",
    outer: "außen",
    layered: "lagenweise",
    smeared: "verschmiert",
    top: "oben",
    middle: "Mitte",
    bottom: "unten",
    upper: "oben",
    lower: "unten",
    max: "Maximum",
    top_left: "oben links",
    top_right: "oben rechts",
    web: "Steg",
    web_left: "Steg links",
    web_right: "Steg rechts",
    bottom_left: "unten links",
    bottom_right: "unten rechts",
    loaded: "belastet",
    open: "offen",
    lap: "außen",
    "half middle": "halbe Mitte",
    net_tension: "Nettoquerschnitt",
    bearing: "Lochleibung",
    shearout: "Ausriss",
    bolt_shear: "Abscheren",
    shear: "Schub",
    local_buckling: "Beulen",
    strength: "Festigkeit",
    d16_d26_neglected: "ohne D₁₆, D₂₆",
    coupled: "mit Kopplung",
    a16_a26_b16_b26_d16_d26_neglected: "ohne A₁₆, A₂₆, B₁₆, B₂₆, D₁₆, D₂₆",
    axial: "axial",
    bending: "Biegung",
    pressure: "Druck",
    torsion: "Torsion",
    used: "verwendet",
    shell_theory: "Schalentheorie",
    sp8007: "SP-8007",
  }),
);

/** `middle 23` and `12 upper` are a place and a number. */
export const labelIn = (label: string, locale: Locale): string =>
  locale === "de" ? (LABELS_DE.get(label) ?? label.replace(/^[a-z]+(?= \d+$)|(?<=^\d+ )[a-z]+$/, (word) => LABELS_DE.get(word) ?? word)) : label;
