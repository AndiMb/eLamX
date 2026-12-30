import { describe, expect, it } from "vitest";
import { type Locale, type MessageKey, type MessageParams, translate } from "../../i18n";
import type { SandwichCheck } from "../../lib/generated/SandwichCheck";
import type { SandwichDetail } from "../../lib/generated/SandwichDetail";
import type { SandwichError } from "../../lib/generated/SandwichError";
import type { SandwichWarning } from "../../lib/generated/SandwichWarning";
import { defaultSandwichInput } from "../../store/analyses/sandwich";
import { detailText, errorText, missingText, type Texts, warningText } from "./texts";

// Records, so that a code added to the core does not compile until it is here.
const CHECKS = Object.keys({
  face_top: 0, face_bottom: 0, core_shear: 0, core_normal: 0, buckling: 0, wrinkling_top: 0, wrinkling_bottom: 0,
  wrinkling_formula_top: 0, wrinkling_formula_bottom: 0, dimpling_top: 0, dimpling_bottom: 0,
} satisfies Record<SandwichCheck, 0>) as SandwichCheck[];
const ERRORS: { [C in SandwichError["code"]]: Extract<SandwichError, { code: C }> } = {
  value: { code: "value", field: "length" },
  support: { code: "support" },
  span: { code: "span" },
  load_span: { code: "load_span" },
  no_layers: { code: "no_layers" },
  missing_material: { code: "missing_material", material: "m" },
  material: { code: "material" },
  singular: { code: "singular" },
  not_converged: { code: "not_converged" },
  memory: { code: "memory" },
  overflow: { code: "overflow" },
  cancelled: { code: "cancelled" },
  request: { code: "request", reason: "why" },
};
const DETAILS: { [K in Exclude<SandwichDetail["kind"], "none">]: Extract<SandwichDetail, { kind: K }> } = {
  ply: { kind: "ply", number: 1, failure: "FiberFailureTension" },
  core_l: { kind: "core_l" },
  core_w: { kind: "core_w" },
  tension: { kind: "tension" },
  compression: { kind: "compression" },
  direction: { kind: "direction", angle: 3 },
};
const WARNINGS: { [K in SandwichWarning["kind"]]: Extract<SandwichWarning, { kind: K }> } = {
  coarse_mesh: { kind: "coarse_mesh" },
  missing_strength: { kind: "missing_strength", check: "face_top", material: "m", missing: ["r_par_ten", "r_shear"] },
  criterion: { kind: "criterion", check: "face_top", material: "m", message: "why" },
  no_result: { kind: "no_result", check: "wrinkling_top" },
};

const texts = (locale: Locale): Texts => ({
  locale,
  t: (key: MessageKey, params?: MessageParams) => translate(locale, key, params),
  materialName: (id) => `<${id}>`,
});

describe.each(["de", "en"] as const)("what the sandwich's codes are called in %s", (locale) => {
  const x = texts(locale);
  // Neither empty, nor the bare key, nor with a gap left open
  const good = (text: string) => {
    expect(text).toBeTruthy();
    expect(text).not.toMatch(/sandwich\.|undefined|\{\w+\}/);
  };

  it("has a text for every error, warning, detail and check", () => {
    for (const error of Object.values(ERRORS)) good(errorText(error, { length: "positive" }, x));
    good(errorText(null, {}, x));
    for (const warning of Object.values(WARNINGS)) good(warningText(warning, x));
    for (const detail of Object.values(DETAILS)) good(detailText(detail, x));
    for (const check of CHECKS) for (const why of ["mesh", "strength", "no_result"] as const) good(missingText({ check, why }, x));
  });

  it("names every number that can be refused", () => {
    const numbers = Object.entries(defaultSandwichInput()).filter(([, v]) => typeof v === "number");
    for (const [field] of numbers) {
      const text = errorText({ code: "value", field }, {}, x);
      good(text);
      expect(text, field).not.toContain(field);
    }
  });
});

it("says the same codes differently in both languages", () => {
  for (const error of Object.values(ERRORS)) expect(errorText(error, {}, texts("de"))).not.toBe(errorText(error, {}, texts("en")));
});
