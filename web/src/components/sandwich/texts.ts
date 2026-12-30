// What the core's codes are called.
import type { SandwichDetail } from "../../lib/generated/SandwichDetail";
import type { SandwichError } from "../../lib/generated/SandwichError";
import type { SandwichRange } from "../../lib/generated/SandwichRange";
import type { SandwichWarning } from "../../lib/generated/SandwichWarning";
import type { MissingCheck } from "../../lib/sandwich/verdict";
import { failureModeLabel, type Locale, type MessageKey, type useT } from "../../i18n";
import { formatFixed } from "../../lib/numberFormat";

export interface Texts {
  t: ReturnType<typeof useT>;
  locale: Locale;
  /** The name of a material of the project, by its id. */
  materialName: (id: string) => string;
}

const SYMBOLS: Record<string, string> = {
  core_el: "E_L",
  core_ew: "E_W",
  core_et: "E_T",
  core_nulw: "ν_LW",
  core_glw: "G_LW",
  core_glt: "G_LT",
  core_gwt: "G_WT",
  core_tension: "R_T⁺",
  core_compression: "R_T⁻",
  core_shear_l: "R_LT",
  core_shear_w: "R_WT",
  core_density: "ρ",
  nx: "n_x",
  ny: "n_y",
  nxy: "n_xy",
};

/** What an input is called where it stands in a sentence. */
export function fieldText(field: string, t: Texts["t"]): string {
  if (field in SYMBOLS) return SYMBOLS[field];
  const key = `sandwich.input.${field}` as MessageKey;
  const text = t(key);
  return text && text !== key ? text : field;
}

function strengthText(name: string, t: Texts["t"]): string {
  const [, direction, sense] = name.split("_");
  if (direction === "shear") return "R∥⊥";
  return `R${direction === "par" ? "∥" : "⊥"}${t(sense === "ten" ? "material.sym.tension" : "material.sym.compression")}`;
}

export function detailText(detail: SandwichDetail, { t, locale }: Texts): string {
  switch (detail.kind) {
    case "none":
      return "";
    case "ply":
      return t("sandwich.detail.ply", { number: detail.number, failure: failureModeLabel(locale, detail.failure) || detail.failure });
    case "direction":
      return t("sandwich.detail.direction", { angle: formatFixed(detail.angle, 0, locale) });
    default:
      return t(`sandwich.detail.${detail.kind}`);
  }
}

export function warningText(warning: SandwichWarning, { t, materialName }: Texts): string {
  if (warning.kind === "coarse_mesh") return t("sandwich.warning.mesh");
  const check = t(`sandwich.check.${warning.check}`);
  switch (warning.kind) {
    case "missing_strength":
      return t("sandwich.warning.missing_strength", {
        check,
        material: materialName(warning.material),
        missing: warning.missing.map((name) => strengthText(name, t)).join(", "),
      });
    case "criterion":
      return t("sandwich.warning.criterion", { check, material: materialName(warning.material), message: warning.message });
    case "no_result":
      return t("sandwich.warning.no_result", { check });
  }
}

export function missingText({ check, why }: MissingCheck, { t }: Texts): string {
  const name = t(`sandwich.check.${check}`);
  return why === "mesh" ? t("sandwich.missing.mesh", { check: name }) : name;
}

/** `reason` null: the module itself failed. */
export function errorText(reason: SandwichError | null, ranges: Record<string, SandwichRange>, { t, materialName }: Texts): string {
  if (reason === null) return t("sandwich.error.internal");
  switch (reason.code) {
    case "value":
      return t("sandwich.error.value", { field: fieldText(reason.field, t), range: t(`sandwich.range.${ranges[reason.field] ?? "any"}`) });
    case "missing_material":
      return t("sandwich.error.missing_material", { material: materialName(reason.material) });
    case "request":
      return t("sandwich.error.request", { message: reason.reason });
    case "cancelled":
      return t("sandwich.cancelled");
    default:
      return t(`sandwich.error.${reason.code}`);
  }
}
