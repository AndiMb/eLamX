// The calculation core's messages, in the language of the page.
//
// The core writes English, for whoever calls it. A page tells its messages
// apart by their fixed words and says the same in the reader's language. One
// that is not listed here is shown as the core wrote it - never swallowed.
//
// `translate` applies this to every `{message}` parameter, so
// `t("....error", { message })` needs nothing further, and a bare message is
// `t("coreError.plain", { message })`. Code that asks which error it is has to
// ask the original.
import type { en } from "../i18n/parts/coreError";

type CoreErrorKey = Exclude<keyof typeof en, "coreError.plain">;

/** The core's words per message; `{name}` stands for what varies in them and
 *  is the placeholder of the same name in the translation. */
const CORE_WORDS: Record<CoreErrorKey, readonly string[]> = {
  "coreError.material": [
    "material '{id}' not found",
    "unknown material '{id}'",
    "material '{id}' is not in the catalogue",
    "Das Laminat verweist auf das Material '{id}', das nicht übergeben wurde",
  ],
  "coreError.fibre": [
    "Material '{material}': Faser '{id}' fehlt",
  ],
  "coreError.matrix": [
    "Material '{material}': Matrix '{id}' fehlt",
  ],
  "coreError.criterion": [
    "failure criterion '{id}' not found in the registry",
    "unknown criterion '{id}'",
  ],
  "coreError.noLayers": [
    "the laminate has no layers",
  ],
  "coreError.parameter": [
    "material '{id}' is missing the additional value '{key}'",
  ],
  "coreError.negativeRoot": [
    "{context}: illegal negative value under a square root ({value})",
  ],
  "coreError.noReserve": [
    "the criterion produced no finite reserve factor anywhere",
  ],
  "coreError.vesselRadius": [
    "mean radius must be positive, got {value}",
  ],
  "coreError.cutoutStiffness": [
    "the characteristic equation has a real root, so this stiffness is not one a plate can have and the hole solution does not apply",
  ],
  "coreError.cutoutFew": [
    "a contour needs at least 5 points, got {value}",
  ],
  "coreError.cutoutMany": [
    "{value} contour points is more than the {max} a contour is sampled at",
  ],
  "coreError.cutoutAspect": [
    "the aspect ratio {value} is beyond the {max} this hole shape is mapped for",
  ],
  "coreError.cutoutSize": [
    "the hole needs positive dimensions",
  ],
  "coreError.cutoutRoots": [
    "two characteristic roots coincide (they differ by {value}), so the four complex potentials are not independent and this solution does not apply to this stack - a quasi-isotropic unsymmetric layup is the usual way to land here",
  ],
  "coreError.cutoutSingular": [
    "the potentials could not be solved for: the system is singular, which means this stiffness does not determine them",
  ],
  "coreError.envelopeFew": [
    "alpha_steps={a}, beta_steps={b}: both must be at least 2",
  ],
  "coreError.envelopeMany": [
    "alpha_steps={a}, beta_steps={b}: neither may exceed {max}",
  ],
  "coreError.noDirection": [
    "the load is zero and has no direction",
  ],
  "coreError.notDefinite": [
    "stiffness matrix is not positive definite (leading minor {index} is non-positive)",
  ],
  "coreError.polynomial": [
    "not a polynomial: needs at least a linear term with a non-zero leading coefficient",
  ],
  "coreError.rootSteps": [
    "the root finder did not converge within {max} steps",
  ],
  "coreError.searchAngles": [
    "the search needs at least one ply angle to choose from",
  ],
  "coreError.searchRequirement": [
    "the search needs at least one requirement - without one, the empty laminate is already optimal",
  ],
  "coreError.searchThickness": [
    "the ply thickness must be positive",
  ],
  "coreError.searchGenetic": [
    "a genetic search needs at least one parent and one child",
  ],
  "coreError.searchExhausted": [
    "the exhaustive search looked at {value} stacking sequences without finding one that carries the load - it enumerates every order, so the work grows as angles^layers",
  ],
  "coreError.searchNone": [
    "no stack of up to {value} plies from these angles carries the load",
  ],
  "coreError.terms": [
    "Ritz term counts m={m}, n={n} must each be within 1..={max}",
    "term counts m={m}, n={n} must be within 1..={max}",
    "m={m}, n={n}: the terms must be within 1..={max}",
  ],
  "coreError.plateSize": [
    "plate dimensions must be positive (got length={length}, width={width})",
    "plate dimensions must be positive, got {length} x {width}",
  ],
  "coreError.noInPlane": [
    "all in-plane load flows are zero - nothing to scale",
  ],
  "coreError.noTransverse": [
    "no transverse load acts on the plate",
  ],
  "coreError.support": [
    "the plate is not supported enough to have a unique deflection",
  ],
  "coreError.ply": [
    "ply {value} is outside a stack of {count}",
  ],
  "coreError.grid": [
    "grid resolution {value} must be within {min}..={max}",
  ],
  "coreError.coefficients": [
    "coefficients for {m}x{n} terms, but the shape functions are tabulated for 1..={max}",
  ],
  "coreError.vibrationSymmetric": [
    "free vibration needs a symmetric laminate: an unsymmetric one couples in-plane and bending inertia, which this analysis does not model",
  ],
  "coreError.noMass": [
    "the laminate has no mass - every ply's density is zero, so it has no natural frequency",
  ],
  "coreError.springInSymmetric": [
    "spring-in needs a symmetric laminate: an unsymmetric one warps as it cools instead of only shrinking, and a single expansion coefficient no longer describes the corner",
  ],
  "coreError.bendRadius": [
    "the bend radius {value} mm is smaller than half the laminate thickness {half} mm, so the inner surface would turn inside out",
  ],
  "coreError.springInThermal": [
    "1 + alpha_thick * delta_T is zero (alpha_thick = {alpha} 1/K, delta_T = {deltaT} K), so the model has no finite answer",
  ],
  "coreError.springInCure": [
    "1 + the through-thickness cure shrinkage is zero (eps = {value}), so the model has no finite answer",
  ],
  "coreError.sweepStep": [
    "the angle step must be within 0.1..=360 degrees, not {value}",
  ],
  "coreError.samples": [
    "samples must be within 2..={max}, not {value}",
  ],
  "coreError.shape": [
    "mode shape is {rows}x{columns}, but the input declares m={m}, n={n}",
    "coefficient grid is {rows}x{columns}, but the input declares m={m}, n={n}",
  ],
  "coreError.quality": [
    "quality must be within 0.1..=10, not {value}",
  ],
  "coreError.internal": [
    "the calculation core failed internally ({text})",
  ],
  "coreError.stopped": [
    "calculation worker stopped",
  ],
  "coreError.input": [
    "{text} at line {line} column {column}",
  ],
};

const RULES = (Object.entries(CORE_WORDS) as [CoreErrorKey, readonly string[]][]).flatMap(([key, wordings]) =>
  wordings.map((words) => {
    const names: string[] = [];
    const pattern = words
      .split(/\{(\w+)\}/)
      .map((part, i) => {
        if (i % 2 === 0) return part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
        names.push(part);
        return "(.+?)";
      })
      .join("");
    // `String(error)` of an Error puts its name in front.
    return { key, names, pattern: new RegExp(`^(?:Error: )?${pattern}$`, "s") };
  }),
);

const NUMBER = /^-?\d+(\.\d+)?(e[+-]?\d+)?$/i;

/** The translation's key and parameters for a message of the core, or null
 *  for one that is not known here. */
export function coreMessage(
  message: string,
  decimal: "." | ",",
): { key: CoreErrorKey; params: Record<string, string> } | null {
  for (const { key, names, pattern } of RULES) {
    const match = pattern.exec(message);
    if (!match) continue;
    const params = Object.fromEntries(
      names.map((name, i) => {
        const text = match[i + 1];
        return [name, NUMBER.test(text) ? text.replace(".", decimal) : text];
      }),
    );
    return { key, params };
  }
  return null;
}
