// What the calculations of details report, in words.
//
// The core sends codes; their fields and properties are its own names, which
// a reader finds here by what the window calls them.
import type { DetailError } from "../generated/DetailError";
import type { DetailNote } from "../generated/DetailNote";
import type { DetailKey, DetailT } from "../../i18n/details";
import type { MessageKey } from "../../i18n";
import { decimalSeparator, formatFixed, formatSignificant } from "../numberFormat";

/** The label of an input beside its name in the core. */
export const FIELD_LABELS: Record<string, DetailKey | MessageKey> = {
  load: "joints.in.load",
  diameter: "joints.in.diameter",
  pitch_width: "joints.in.pitch.width",
  pitch_length: "joints.in.pitch.length",
  edge_distance: "joints.in.edge.distance",
  bolts: "joints.in.bolts",
  shear_planes: "joints.in.shearPlanes",
  partner_e: "joints.in.partner.e",
  partner_t: "joints.in.partner.t",
  bolt_e: "joints.in.bolt.e",
  allow_tension: "joints.in.allow.tension",
  allow_bearing: "joints.in.allow.bearing",
  allow_shearout: "joints.in.allow.shearout",
  allow_bolt_shear: "joints.in.allow.bolt.shear",
  relief_c: "joints.in.relief.c",
  overlap: "joints.in.overlap",
  bond_thickness: "joints.in.bond.thickness",
  adhesive_e: "field.adhesive_e",
  adhesive_g: "field.adhesive_g",
  allow_shear: "field.allow_shear",
  allow_peel: "field.allow_peel",
  web_height: "profile.in.web.height",
  flange_width_top: "profile.in.flange.width.top",
  flange_width_bottom: "profile.in.flange.width.bottom",
  length: "profile.in.length",
  fixity: "profile.in.fixity",
  force_n: "profile.in.force.n",
  moment_y: "profile.in.moment.y",
  moment_z: "profile.in.moment.z",
  torque: "profile.in.torque",
  strength0: "field.strength0",
  distance: "field.distance",
  width: "field.width",
  measured: "field.measured",
  axial_force: "field.axial_force",
  bending_moment: "field.bending_moment",
  pressure: "parts.vessel.pressure",
  radius: "field.radius",
  opening_moment: "field.opening_moment",
  q_x: "field.q_x",
  q_y: "field.q_y",
  areal_weight: "field.areal_weight",
  fibre_density: "field.fibre_density",
  matrix_density: "field.matrix_density",
  resin_content: "plyThickness.resin",
  thickness: "plyThickness.thickness",
  factor: "tests.take.factor",
  extent: "field.extent",
  strength: "tests.take.target",
};

/** Symbols of the properties of a material the details need. */
const PROPERTY_SYMBOLS: Record<string, string> = { g13: "G13", g23: "G23", r13: "R13", r23: "R23", r33t: "R33t" };

export const plain = (label: string) => label.replaceAll("_", "");

interface Context {
  t: DetailT;
  locale: string;
}

function params(message: DetailError | DetailNote, { t, locale }: Context): Record<string, string> {
  const texts: Record<string, string> = {};
  const property = (p: { property: string; material: string }) =>
    [(p.property === "r33t" && locale === "de" ? "R33z" : PROPERTY_SYMBOLS[p.property]) ?? p.property, p.material].filter(Boolean).join(" – ");
  for (const [name, value] of Object.entries(message)) {
    if (name === "code") continue;
    const field = (id: string) => (FIELD_LABELS[id] ? plain(t(FIELD_LABELS[id])) : id);
    texts[name] =
      name === "fields"
        ? (value as string[]).map(field).join(", ")
        : name === "field"
          ? field(value as string)
          : name === "properties"
            ? (value as { property: string; material: string }[]).map(property).join(", ")
            : name === "property"
              ? property(value as { property: string; material: string })
              : message.code === "off_axis_peak"
                ? formatFixed(value as number, name === "angle" ? 1 : 2, locale)
                : typeof value === "number"
                  ? formatSignificant(value, 4, locale)
                  : String(value);
  }
  if (message.code === "ambiguous") {
    texts.thousands = message.text.replace(/[.,]/, "");
    texts.decimal = message.text.replace(/[.,]/, decimalSeparator(locale));
  }
  return texts;
}

export function noteText(note: DetailNote, context: Context): string {
  return context.t(`note.${note.code}`, params(note, context));
}

/** Reads what a call was rejected with. Anything but a `DetailError` is a
 *  failure of the core itself, which has only its words. */
export function detailError(thrown: string): DetailError {
  try {
    const parsed: unknown = JSON.parse(thrown);
    if (typeof parsed === "object" && parsed !== null && "code" in parsed) return parsed as DetailError;
  } catch {
    // Not JSON: plain words.
  }
  return { code: "core", message: thrown };
}

export function errorText(error: DetailError, context: Context): string {
  const texts = params(error, context);
  // `{message}` is translated by the app's own list of the core's words.
  return context.t(`error.${error.code}`, error.code === "core" ? { message: error.message } : texts);
}

/** Errors that only say what is still to be entered. */
const INCOMPLETE: readonly DetailError["code"][] = ["no_load", "missing", "too_few"];
export const isIncomplete = (error: DetailError) => INCOMPLETE.includes(error.code);
