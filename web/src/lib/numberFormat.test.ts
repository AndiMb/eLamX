import { describe, expect, it } from "vitest";
import {
  blockScale,
  formatEditable,
  formatFixed,
  formatMatrixEntry,
  formatNumber,
  formatRaw,
  formatFixedBeside,
  formatReserve,
  formatSignificantBeside,
  formatScientific,
  formatSignificant,
  isFiniteResult,
  matrixScale,
  NEGLIGIBLE_FRACTION,
  NO_VALUE,
  parseLocaleNumber,
  readNumber,
  withoutNoise,
} from "./numberFormat";
import { createQuantityFormatter } from "./quantityFormat";

describe("formatEditable", () => {
  it("keeps every digit and only swaps the decimal separator", () => {
    expect(formatEditable(0.000001, "de")).toBe("0,000001");
    expect(formatEditable(0.000001, "en")).toBe("0.000001");
    expect(formatEditable(1000, "de")).toBe("1000");
    expect(formatEditable(-0.1234567891234, "de")).toBe("-0,1234567891234");
  });

  it("round-trips through parseLocaleNumber, exponent form included", () => {
    for (const value of [0.0003, 1e-7, 2.5e21, -12.75]) {
      expect(parseLocaleNumber(formatEditable(value, "de"), "de")).toBe(value);
    }
  });
});

describe("parseLocaleNumber", () => {
  it("accepts both decimal separators where only one reading is possible", () => {
    expect(parseLocaleNumber("1234.5", "de")).toBe(1234.5);
    expect(parseLocaleNumber("1234,5", "de")).toBe(1234.5);
    expect(parseLocaleNumber("1234,5", "en")).toBe(1234.5);
    expect(parseLocaleNumber("-2.5e-3", "de")).toBe(-0.0025);
    // A ply thickness, typed with a point in every language.
    for (const locale of ["de", "en"]) {
      expect(parseLocaleNumber("0.125", locale)).toBe(0.125);
      expect(parseLocaleNumber("0,125", locale)).toBe(0.125);
      expect(parseLocaleNumber(".125", locale)).toBe(0.125);
      expect(parseLocaleNumber("0.5", locale)).toBe(0.5);
      expect(parseLocaleNumber("12.5000", locale)).toBe(12.5);
    }
  });

  it("does not guess whether a separator groups thousands", () => {
    for (const text of ["1.000", "4.800", "-12.500", "123.456", "1.000,5", "1,000.5", "1.000.000", "1.000e3"]) {
      expect(readNumber(text, "de"), text).toMatchObject({ ok: false, reason: "ambiguous" });
    }
    for (const text of ["1,000", "-4,800", "1,000.5", "1.000,5", "1,000,000"]) {
      expect(readNumber(text, "en"), text).toMatchObject({ ok: false, reason: "ambiguous" });
    }
    // The language's own decimal separator is never one.
    expect(parseLocaleNumber("1,000", "de")).toBe(1);
    expect(parseLocaleNumber("1.000", "en")).toBe(1);
  });

  it("offers what may have been meant, in the writing of the language", () => {
    expect(readNumber("1.000", "de")).toMatchObject({ readings: ["1000", "1,000"] });
    expect(readNumber("-4,800", "en")).toMatchObject({ readings: ["-4800", "-4.800"] });
    expect(readNumber("1.000,5", "de")).toMatchObject({ readings: ["1000,5"] });
    expect(readNumber("1.000.000", "de")).toMatchObject({ readings: ["1000000"] });
  });

  it("reads a typographic minus and a pasted blank around the number", () => {
    expect(parseLocaleNumber("\u22125", "de")).toBe(-5);
    expect(parseLocaleNumber("\u20135,5", "de")).toBe(-5.5);
    expect(parseLocaleNumber("\u00a01e\u22123 ", "de")).toBe(0.001);
    expect(parseLocaleNumber("+5", "de")).toBe(5);
  });

  it("says that a text is no number, and that there is none", () => {
    for (const text of ["-", ".", "-.", "1e", "abc", "12x", "200 N", "1e999", "1 000"]) {
      expect(readNumber(text, "de"), text).toEqual({ ok: false, reason: "notANumber" });
      expect(parseLocaleNumber(text, "de")).toBeNull();
    }
    expect(readNumber(" ", "de")).toEqual({ ok: false, reason: "empty" });
  });
});

describe("the display formatters", () => {
  it("follow the UI's locale, not the machine's", () => {
    expect(formatFixed(1234.5, 1, "en")).toBe("1234.5");
    expect(formatFixed(1234.5, 1, "de")).toBe("1234,5");
  });

  it("never write a bare point where the locale wants a comma", () => {
    // The finding that started this: "3.019e+4" beside "0,40" put the same
    // character in two meanings on one screen.
    for (const formatted of [
      formatScientific(30190, 3, "de"),
      formatFixed(0.4, 2, "de"),
      formatSignificant(1.23456, 4, "de"),
    ]) {
      expect(formatted).not.toMatch(/\d\.\d/);
    }
  });

  it("report a non-finite solver result instead of crashing on it", () => {
    // serde_json writes null for NaN/Infinity, so these arrive in fields the
    // DTOs type as number.
    for (const value of [null, undefined, NaN, Infinity]) {
      expect(formatFixed(value as number, 2, "en")).toBe(NO_VALUE);
      expect(formatScientific(value as number, 2, "en")).toBe(NO_VALUE);
      expect(formatSignificant(value as number, 2, "en")).toBe(NO_VALUE);
      expect(formatNumber(value as number, { decimals: 2, notation: "fixed" }, "en")).toBe(NO_VALUE);
      expect(isFiniteResult(value as number)).toBe(false);
    }
  });
});

describe("the matrix zero threshold", () => {
  const abd = [
    [1.2e5, 4.0e4, 0],
    [4.0e4, 1.2e5, 0],
    [0, 0, 3.0e4],
  ];

  it("scales against the matrix's own largest entry", () => {
    expect(matrixScale(abd)).toBe(1.2e5);
    expect(matrixScale([[NaN, 3], [-7, 2]])).toBe(7);
  });

  it("prints arithmetic noise as zero", () => {
    // A balanced laminate's B block is exactly zero but comes back as ~1e-13.
    const noise = 1e-13;
    expect(noise).toBeLessThan(NEGLIGIBLE_FRACTION * matrixScale(abd));
    expect(formatMatrixEntry(noise, matrixScale(abd), 3, "de")).toBe("0,0");
  });

  it("still prints a small but real entry", () => {
    const real = 1.5;
    expect(formatMatrixEntry(real, matrixScale(abd), 3, "en")).toMatch(/1\.500/);
  });

  it("passes a non-finite entry through as no value", () => {
    expect(formatMatrixEntry(null, 1, 3, "en")).toBe(NO_VALUE);
  });
});

describe("raw values", () => {
  it("keeps six digits and never hides a small number as a zero", () => {
    expect(formatRaw(517.74193, "en")).toBe("517.742");
    expect(formatRaw(0, "en")).toBe("0");
    expect(formatRaw(8.441451e-16, "en")).toBe("8.44145E-16");
  });
});

describe("withoutNoise", () => {
  it("drops the arithmetic's remainder and nothing else", () => {
    expect(withoutNoise(8.4e-16, 500)).toBe(0);
    expect(withoutNoise(-0.42, 500)).toBe(-0.42);
    expect(withoutNoise(0, 0)).toBe(0);
  });
});

describe("no thousands separators", () => {
  const VALUES = [140906, 1234567.891, -98765.4, 1e12];
  it("in any formatter, in either language", () => {
    for (const locale of ["de", "en"]) {
      const mark = locale === "de" ? "," : ".";
      for (const v of VALUES) {
        for (const text of [
          formatFixed(v, 2, locale),
          formatSignificant(v, 6, locale),
          formatRaw(v, locale),
          formatNumber(v, { decimals: 1, notation: "fixed" }, locale),
          formatReserve(v, { decimals: 3, notation: "fixed" }, locale),
        ]) {
          // Digits, at most one decimal mark, an exponent - nothing between.
          expect(text).toMatch(new RegExp(`^-?\\d+(\\${mark}\\d+)?(E-?\\d+)?$`));
        }
      }
    }
    expect(formatRaw(140906, "de")).toBe("140906");
  });

  it("and no formatter is made anywhere else", () => {
    const sources = import.meta.glob("../**/*.{ts,tsx}", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    for (const [file, text] of Object.entries(sources)) {
      if (/numberFormat\.(test\.)?ts$/.test(file)) continue;
      expect(text.includes("Intl.NumberFormat"), file).toBe(false);
      // Dates may be localized, numbers go through this module.
      for (const line of text.split("\n")) {
        if (line.includes("toLocaleString(")) expect(line, file).toMatch(/dateStyle/);
      }
    }
  });
});

describe("rounding hides nothing", () => {
  const RF = { decimals: 3, notation: "fixed" } as const;

  it("writes 1 only for exactly 1", () => {
    expect(formatReserve(0.9996, RF, "de")).toBe("0,9996");
    expect(formatReserve(1.0004, RF, "de")).toBe("1,0004");
    expect(formatReserve(0.99999996, RF, "en")).toBe("0.99999996");
    expect(formatReserve(1, RF, "de")).toBe("1,000");
    expect(formatReserve(1.4814, RF, "de")).toBe("1,481");
    expect(formatReserve(1 - 2 ** -53, RF, "en")).not.toMatch(/^1/);
  });

  it("does the same for the margin, whose limit is 0, and in powers of ten", () => {
    expect(formatReserve(-0.0004, RF, "de")).toBe("-0,0004");
    expect(formatReserve(-2.2e-16, RF, "en")).toBe("-2.200E-16");
    expect(formatReserve(0, RF, "en")).toBe("0.000");
    expect(formatReserve(0.9996, { decimals: 2, notation: "scientific" }, "en")).toBe("9.996E-1");
  });

  it("keeps the text on the side of the limit the number is on", () => {
    for (let k = 1; k < 16; k++) {
      for (const v of [1 - 10 ** -k, 1 + 10 ** -k]) {
        expect(Number(formatReserve(v, RF, "en")) < 1).toBe(v < 1);
      }
    }
  });

  it("writes a power of ten where the decimals would leave a zero", () => {
    expect(formatNumber(0.00004, { decimals: 4, notation: "fixed" }, "de")).toBe("4,0000E-5");
    expect(formatNumber(3e-17, { decimals: 4, notation: "fixed" }, "de")).toBe("0,0000");
    expect(formatNumber(-3e-17, { decimals: 1, notation: "fixed" }, "de")).toBe("0,0");
  });

  it("measures an ABD entry against its own block", () => {
    const zero = [0, 0, 0];
    const abd = [
      [6e4, 0, 0, ...zero],
      [0, 6e4, 0, ...zero],
      [0, 0, 2e4, 3e-6, 0, 0],
      [...[0, 0, 3e-6], 5e-3, 0, 0],
      [...zero, 0, 5e-3, 1e-9],
      [...zero, 0, 1e-9, 1e-3],
    ];
    const text = (i: number, j: number) => formatMatrixEntry(abd[i][j], blockScale(abd, i, j), 3, "en");
    // All three were "0.0" against the largest entry of the whole matrix.
    expect(text(2, 3)).toBe("3.000E-6");
    expect(text(4, 5)).toBe("1.000E-9");
    expect(text(0, 1)).toBe("0.0");
  });
});

describe("a value read against a limit", () => {
  it("is on the same side of it as the text", () => {
    expect(formatSignificantBeside(0.99996, 1, 4, "de")).toBe("0,99996");
    expect(formatSignificantBeside(1.00004, 1, 4, "en")).toBe("1.00004");
    expect(formatSignificantBeside(1, 1, 4, "en")).toBe("1");
    expect(formatSignificantBeside(0.51782, 1, 4, "en")).toBe("0.5178");
    // A series rejected at the 5 % level, and a flow just below the applied one.
    expect(formatSignificantBeside(0.0496, 0.05, 2, "en")).toBe("0.0496");
    expect(formatSignificantBeside(-99.996, -100, 4, "en")).toBe("-99.996");
    expect(formatFixedBeside(0.9996, 1, 3, "de")).toBe("0,9996");
    // 5 plies of 52 where a tenth is asked for.
    expect(formatFixedBeside(9.615, 10, 0, "en")).toBe("9.6");
    expect(formatFixedBeside(12.5, 10, 0, "en")).toBe("13");
    expect(formatSignificantBeside(NaN, 1, 4, "en")).toBe(formatFixedBeside(null, 1, 4, "en"));
  });

  it("keeps a raw reserve factor off 1, but not the arithmetic's noise", () => {
    expect(formatRaw(0.99999961, "en")).toBe("0.9999996");
    expect(formatRaw(1 - 2 ** -52, "en")).toBe("1");
    expect(formatRaw(0.9995, "en")).toBe("0.9995");
  });

  it("holds for a deflection and its limit in the user's unit", () => {
    const format = createQuantityFormatter("thickness", { unitId: null, decimals: 3, notation: "fixed" }, "en");
    expect(format.compact(5.00004, 5)).toBe("5.00004");
    expect(format.compact(4.2, 5)).toBe("4.200");
    expect(format.compact(5.00004)).toBe("5.000");
  });
});
