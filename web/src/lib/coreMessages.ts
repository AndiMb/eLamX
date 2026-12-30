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
    "Material '{material}': Faser '{id}' ist nicht im Projekt",
  ],
  "coreError.matrix": [
    "Material '{material}': Matrix '{id}' ist nicht im Projekt",
  ],
  "coreError.criterion": [
    "failure criterion '{id}' does not exist",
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
  "coreError.criterionResult": [
    "the criterion '{id}' has no result for this material",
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
    "1 + alpha_thick * delta_T is not positive: the thickness would shrink to nothing (alpha_thick = {alpha} 1/K, delta_T = {deltaT} K), so the model has no finite answer",
  ],
  "coreError.springInCure": [
    "1 + the through-thickness cure shrinkage is not positive: the thickness would shrink to nothing (eps = {value}), so the model has no finite answer",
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
  "coreError.levels": [
    "the load levels of ply {ply} must be greater than 0 and at most {max}",
  ],
  "coreError.isTube": [
    "axial force, bending, torque and length need the calculation of a tube",
  ],
  "coreError.file.value": [
    "{context}: der Wert '{text}' ist nicht zulässig",
  ],
  "coreError.plyThickness": [
    "the thickness of ply {value} must not be negative",
  ],
  "coreError.stiffnesses": [
    "the stiffnesses of the material '{id}' are not admissible: E1 must be greater than 0, E2 and G12 must not be negative",
  ],
  "coreError.poisson": [
    "the material '{id}' is not admissible: |nue12| = {value} must be smaller than sqrt(E1/E2) = {max}. Are E1 and E2 swapped?",
  ],
  "coreError.plyNumbers": [
    "the angle, the offset or an expansion coefficient of ply {value} is not a finite number",
  ],
  "coreError.noStiffness": [
    "the laminate has no stiffness against at least one load; check thicknesses, stiffnesses and offset",
  ],
  "coreError.degradation": [
    "the degradation factor {value} must be between 0 and 1",
  ],
  "coreError.loads": [
    "the loads or strains are not finite numbers or too large",
    "the loads have to be finite numbers",
    "a load flow is not a finite number",
    "a load or its position is not a finite number",
  ],
  "coreError.innerRadius": [
    "the inner radius must be positive and finite, got {value}",
  ],
  "coreError.pressure": [
    "the pressure is not a finite number: {value}",
  ],
  "coreError.cutoutEdge": [
    "the solution does not leave the edge of the hole free of forces (relative residual {value}), so it is not valid for this laminate",
  ],
  "coreError.noBody": [
    "no failure body: {message}",
  ],
  "coreError.surfaceRows": [
    "the surface has {value} rows, and other ones were given or asked for",
  ],
  "coreError.noPlyReserve": [
    "no reserve factor for ply {value}: {message}",
  ],
  "coreError.missingStrengths": [
    "missing strengths (not greater than zero): {text}",
  ],
  "coreError.biaxialStrength": [
    "no closed failure surface passes through the biaxial strength {value}",
  ],
  "coreError.parameterNegative": [
    "{key} = {value} is not admissible, the value must not be negative",
  ],
  "coreError.parameterPositive": [
    "{key} = {value} is not admissible, the value must be greater than 0",
  ],
  "coreError.openBody": [
    "the criterion is not applicable for these strengths: the failure body is open",
  ],
  "coreError.kinkAngle": [
    "the criterion is not applicable for these strengths: there is no kink angle of the fibres",
  ],
  "coreError.fractureAngle": [
    "alpha_0 = {value} is not admissible, the angle must be between 0 and 90 degrees",
  ],
  "coreError.undefinedState": [
    "the criterion is undefined for this state",
  ],
  "coreError.notIsotropic": [
    "the material is not isotropic",
  ],
  "coreError.range": [
    "the matrices contain numbers outside the range that can be calculated with",
    "the input or the result is not a finite number",
    "the ply angles and the ply thickness must be finite numbers",
    "the coefficients of the deflection are incomplete or not finite",
  ],
  "coreError.eigenvalues": [
    "the eigenvalue iteration did not converge",
  ],
  "coreError.notCalculable": [
    "Material '{material}': {text} lässt sich aus Faser und Matrix nicht berechnen",
  ],
  "coreError.searchStopped": [
    "the search looked at {value} stacking sequences without coming to an end - the number of sequences grows as angles^layers",
  ],
  "coreError.requirement": [
    "a requirement cannot be evaluated: {message}",
  ],
  "coreError.morePlies": [
    "more plies do not help: with {count} plies the reserve factor is {value}, and it would stay below 1 even with 1000 plies",
  ],
  "coreError.searchParents": [
    "too many parents or children: at most {max} are possible",
  ],
  "coreError.searchMemory": [
    "too many partly filled stacks that carry the load: at most {max} are possible",
  ],
  "coreError.searchCancelled": [
    "the search was cancelled",
  ],
  "coreError.stiffenersCarry": [
    "stiffeners that carry load need the laminate, not only its D matrix",
  ],
  "coreError.termsEach": [
    "Ritz term counts m={m}, n={n} must be within 1..={maxM} and 1..={maxN}",
  ],
  "coreError.rigid": [
    "the plate is not supported enough: it can move as a whole without deforming",
  ],
  "coreError.stiffenerNumber": [
    "stiffener '{id}' has a value that is not a finite number",
  ],
  "coreError.noRawData": [
    "there are no raw data for '{id}'",
  ],
  "coreError.file.xml": [
    "kein gültiges XML: {text}",
  ],
  "coreError.file.root": [
    "kein <elamx>-Wurzelelement",
  ],
  "coreError.file.newer": [
    "das Dateiformat {value} ist neuer als dieses Programm",
  ],
  "coreError.file.missing": [
    "{context}: <{text}> fehlt",
  ],
  "coreError.file.number": [
    "{context}: '{text}' ist keine Zahl",
  ],
  "coreError.file.integer": [
    "{context}: '{text}' ist keine ganze Zahl",
  ],
  "coreError.file.deep": [
    "die Elemente sind tiefer als {max} Ebenen verschachtelt",
  ],
  "coreError.file.unknown": [
    "{context}: '{text}' ist unbekannt",
  ],
  "coreError.file.material": [
    "Lage '{layer}' verweist auf das nicht vorhandene Material '{id}'",
  ],
  "coreError.file.duplicate": [
    "{context}: die Kennung '{id}' ist zweimal mit verschiedenen Werten vergeben",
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

/** What the reader of project files calls the places in one; it writes German. */
const PLACES: [RegExp, string][] = [
  [/Fasermaterial/g, "Fibre"],
  [/Matrixmaterial/g, "Matrix"],
  [/Laminat(?= ')/g, "Laminate"],
  [/Lage(?= ')/g, "Ply"],
  [/Lastfall(?= ')/g, "Load case"],
  [/Berechnung(?= ')/g, "Calculation"],
  [/Beulanalyse/g, "Buckling"],
  [/Last-Ply-Failure-Analyse/g, "Last ply failure"],
  [/Plattenverformung/g, "Plate deformation"],
  [/Schwingungsanalyse/g, "Vibration"],
  [/Ausschnitt/g, "Cutout"],
  [/Drucktank/g, "Pressure vessel"],
  [/Optimierung/g, "Optimisation"],
  [/Versteifung/g, "Stiffener"],
  [/Einzellast/g, "Point load"],
  [/Flächenlast/g, "Surface load"],
  [/Anforderung/g, "Requirement"],
  [/Versagenskriterium|Kriterium/g, "criterion"],
  [/Zusatzwert/g, "additional value"],
  [/Biegesteifigkeit/g, "bending stiffness"],
  [/Verfahren/g, "method"],
  [/Modell/g, "model"],
  [/Bolzenverbindung/g, "Bolted joint"],
  [/Klebverbindung/g, "Bonded joint"],
  [/Versuchsreihe/g, "Test series"],
  [/Profil/g, "profile"],
  [/Form$/g, "shape"],
];
const inEnglish = (place: string) => PLACES.reduce((text, [german, english]) => text.replace(german, english), place);

const NUMBER = /^-?\d+(\.\d+)?(e[+-]?\d+)?$/i;

/** Requests go without the names of materials (see laminateRequestFamily), so
 *  the core can only say which id it means. */
const OF_MATERIAL: ReadonlySet<CoreErrorKey> = new Set(["coreError.stiffnesses", "coreError.poisson", "coreError.parameter"]);
let materialName: (id: string) => string | undefined = () => undefined;
export function nameMaterialsWith(find: (id: string) => string | undefined) {
  materialName = find;
}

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
        // The point is the English page's.
        if (name === "context") return [name, decimal === "." ? inEnglish(text) : text];
        if (name === "id" && OF_MATERIAL.has(key)) return [name, materialName(text) || text];
        if (!NUMBER.test(text)) return [name, text];
        // The core writes every digit it has; what stood in a file stays.
        const digits = name !== "text" && text.includes(".") ? String(Number(Number(text).toPrecision(6))) : text;
        return [name, digits.replace(".", decimal)];
      }),
    );
    return { key, params };
  }
  return null;
}
