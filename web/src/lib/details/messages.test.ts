import { describe, expect, it } from "vitest";
import { translateDetail } from "../../i18n/details";
import { elamx } from "../wasm";
import { detailError, errorText, noteText } from "./messages";

it("says where the edge of the hole is stressed most, as eLamX does", () => {
  const note = { code: "off_axis_peak", factor: 2.33812, angle: 114.80000000000001 } as const;
  const text = (locale: "de" | "en") => noteText(note, { t: (key, params) => translateDetail(locale, key, params), locale });
  expect(text("de")).toContain("bei 114,8° zur Last 2,34-mal so groß wie bei 90°");
  expect(text("en")).toContain("2.34 times as large at 114.8° to the load as at 90°");
});

describe("a list of tests", () => {
  const said = async (values: string, locale: "de" | "en") => {
    const decimal = locale === "de" ? "comma" : "point";
    try {
      const { mean } = JSON.parse(await elamx.compute_coupon_test(JSON.stringify({ input: { values, unit: "MPa", modified_cv: false, decimal } }))) as { mean: number };
      return mean;
    } catch (thrown) {
      return errorText(detailError(thrown instanceof Error ? thrown.message : String(thrown)), { t: (key, params) => translateDetail(locale, key, params), locale });
    }
  };
  it("is not read where a value can mean thousands", async () => {
    expect(await said("4.800 5.100 4.950", "de")).toBe("„4.800“ kann 4800 oder 4,800 bedeuten. Bitte 4800 oder 4,800 eingeben.");
    expect(await said("4,800 5,100 4,950", "en")).toBe('"4,800" can mean 4800 or 4.800. Please enter 4800 or 4.800.');
    expect(await said("4,800 5,100 4,950", "de")).toBeCloseTo(4.95, 12);
    expect(await said("4.800 5.1 4.950", "de")).toBeCloseTo(4.95, 12);
  });
});
