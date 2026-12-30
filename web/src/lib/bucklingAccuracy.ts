import type { MessageKey, MessageParams } from "../i18n";
import type { Ansatz } from "./generated/Ansatz";
import type { BucklingAccuracy as Accuracy } from "./generated/BucklingAccuracy";
import { formatSignificant, formatSignificantBeside } from "./numberFormat";

type Translate = (key: MessageKey, params?: MessageParams) => string;

/** What the check found, as a sentence. */
export function accuracyText(known: Accuracy, chosen: Ansatz, t: Translate, locale: string): string {
  const change =
    known.change === null ? "" : known.change < 5e-5 ? `< ${formatSignificant(0.01, 1, locale)}` : formatSignificant(100 * known.change, 2, locale);
  const values = { m: known.m, n: known.n, change, factor: formatSignificantBeside(known.refined_factor, 1, 4, locale) };
  if (known.inaccurate) {
    const key = chosen === "beam" ? "plates.accuracy.beam" : "plates.accuracy.tooFew";
    return t(known.change === null ? `${key}.none` : key, values);
  }
  return t(known.ansatz === chosen ? "plates.accuracy" : "plates.accuracy.legendre", values);
}
