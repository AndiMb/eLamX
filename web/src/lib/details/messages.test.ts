import { expect, it } from "vitest";
import { translateDetail } from "../../i18n/details";
import { noteText } from "./messages";

it("says where the edge of the hole is stressed most, as eLamX does", () => {
  const note = { code: "off_axis_peak", factor: 2.33812, angle: 114.80000000000001 } as const;
  const text = (locale: "de" | "en") => noteText(note, { t: (key, params) => translateDetail(locale, key, params), locale });
  expect(text("de")).toContain("bei 114,8° zur Last 2,34-mal so groß wie bei 90°");
  expect(text("en")).toContain("2.34 times as large at 114.8° to the load as at 90°");
});
