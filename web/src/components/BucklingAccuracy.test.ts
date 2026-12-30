import { expect, it } from "vitest";
import { translate } from "../i18n";
import type { BucklingAccuracy } from "../lib/generated/BucklingAccuracy";
import { accuracyText } from "./BucklingAccuracy";

const de: Parameters<typeof accuracyText>[2] = (key, params) => translate("de", key, params);
const found = (over: Partial<BucklingAccuracy>): BucklingAccuracy => ({
  refined_factor: 0.5178,
  ansatz: "legendre",
  m: 40,
  n: 40,
  change: 0.0012,
  inaccurate: false,
  ...over,
});

/// The wording of the desktop version, with what to do about it.
it("says how far the buckling load is off, and warns where it is no use", () => {
  expect(accuracyText(found({}), "legendre", de, "de")).toBe("Mit 40 × 40 Termen ist die Beullast 0,12 % kleiner.");
  expect(accuracyText(found({ change: 0 }), "legendre", de, "de")).toContain("< 0,01 %");
  expect(accuracyText(found({}), "beam", de, "de")).toBe("Mit Legendre-Polynomen ist die Beullast 0,12 % kleiner.");
  expect(accuracyText(found({ m: 8, n: 8, change: 0.2, inaccurate: true }), "legendre", de, "de")).toBe(
    "Zu wenige Terme! Mit 8 × 8 Termen ist die Beullast 20 % kleiner. Terme erhöhen.",
  );
  expect(accuracyText(found({ change: 0.112, inaccurate: true }), "beam", de, "de")).toBe(
    "Zu ungenau! Die Beullast ist mindestens 11 % kleiner. Legendre-Polynome wählen.",
  );
  for (const [ansatz, text] of [
    ["legendre", "Zu wenige Terme! Mit 40 × 40 Termen beult die Platte beim 0,5178-Fachen der Last. Terme erhöhen."],
    ["beam", "Zu ungenau! Die Platte beult spätestens beim 0,5178-Fachen der Last. Legendre-Polynome wählen."],
  ] as const) {
    expect(accuracyText(found({ change: null, inaccurate: true }), ansatz, de, "de")).toBe(text);
  }
});
