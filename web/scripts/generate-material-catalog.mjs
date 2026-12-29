// Extracts eLamX's bundled material catalogue from the Java original.
//
// `MaterialDataBase.getMaterials()` is 780 lines of generated setter calls -
// it was itself produced by `MaterialExcelTableReader`, which prints Java
// source from a spreadsheet. So the catalogue has already been through one
// machine translation, and re-typing it by hand for the port would be the only
// step in the chain a human touched. This script is the second machine step.
//
// Run it after changing the Java, and commit the output:
//
//     node web/scripts/generate-material-catalog.mjs [path to the Java sources]
//
// Since eLamX 3.3 there is a second file beside it, `ncamp.elamx`: mean values
// of current prepregs from the public NCAMP reports, appended to the first.
//
// It refuses rather than guesses: a material missing any of the properties,
// or an unknown `type` constant, stops the run. The counts are asserted too,
// so a parse that silently matched half a file cannot pass.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const JAVA = join(
  process.argv[2] ?? join(HERE, "../../eLamX2"),
  "MaterialDatabase/src/de/elamx/materialdb",
);
const SOURCE = join(JAVA, "MaterialDataBase.java");
const NCAMP = join(JAVA, "ncamp.elamx");
const TARGET = join(HERE, "../src/lib/materialCatalog.ts");

/** Java setter -> the field it fills, and whether it is a number. */
const NUMBERS = {
  setEpar: "e_par",
  setEnor: "e_nor",
  setNue12: "nue12",
  setG: "g",
  setRho: "rho",
  setAlphaTPar: "alpha_t_par",
  setAlphaTNor: "alpha_t_nor",
  setBetaPar: "beta_par",
  setBetaNor: "beta_nor",
  setRParTen: "r_par_ten",
  setRParCom: "r_par_com",
  setRNorTen: "r_nor_ten",
  setRNorCom: "r_nor_com",
  setRShear: "r_shear",
};
const STRINGS = {
  setName: "name",
  setFibreType: "fibreType",
  setFibreName: "fibreName",
  setMatrixType: "matrixType",
  setMatrixName: "matrixName",
  setSource: "source",
  setCondition: "condition",
};
// eLamX's own constants, from ExtendedDefaultMaterial.
const KINDS = {
  "ExtendedDefaultMaterial.TYPE_UNKNOWN": "unknown",
  "ExtendedDefaultMaterial.TYPE_UD": "ud",
  "ExtendedDefaultMaterial.TYPE_FABRIC": "fabric",
  "ExtendedDefaultMaterial.TYPE_GELEGE": "ncf",
};

const BASES = {
  "ExtendedDefaultMaterial.BASIS_MEAN": "mean",
  "ExtendedDefaultMaterial.BASIS_A": "A",
  "ExtendedDefaultMaterial.BASIS_B": "B",
};

const java = readFileSync(SOURCE, "utf8");

const entries = new Map();
// The argument is matched to the end of its own line, not to the first
// closing paren: a name like "C-'(HM)' | EP-'-'" has one inside the string.
const call = /^\s*materials\[(\d+)\]\.(set\w+)\((.*)\);\s*$/gm;
for (const [, index, setter, raw] of java.matchAll(call)) {
  const material = entries.get(index) ?? {};
  entries.set(index, material);

  if (setter in NUMBERS) {
    const value = Number(raw);
    if (!Number.isFinite(value)) throw new Error(`${setter}(${raw}) ist keine Zahl`);
    material[NUMBERS[setter]] = value;
  } else if (setter in STRINGS) {
    const text = raw.trim();
    if (!text.startsWith('"') || !text.endsWith('"')) {
      throw new Error(`${setter}(${raw}) ist kein String-Literal`);
    }
    material[STRINGS[setter]] = JSON.parse(text);
  } else if (setter === "setPhi") {
    material.phi = Number(raw);
  } else if (setter === "setType") {
    const kind = KINDS[raw.trim()];
    if (!kind) throw new Error(`unbekannte Materialart ${raw}`);
    material.kind = kind;
  } else if (setter === "setBasis") {
    const basis = BASES[raw.trim()];
    // The end of the class passes a variable, for the user's own files.
    if (!basis) throw new Error(`unbekannte Basis ${raw}`);
    material.basis = basis;
  } else {
    throw new Error(`unbekannter Setter ${setter} - Katalogfeld dazugekommen?`);
  }
}

const EXPECTED = 33;
if (entries.size !== EXPECTED) {
  throw new Error(`${entries.size} Materialien gefunden, ${EXPECTED} erwartet`);
}

// The second file is a small one this project controls, one element per value
// and no markup inside any: enough structure for a pattern, and no parser to
// depend on.
const ELEMENTS = {
  Epar: "e_par",
  Enor: "e_nor",
  nue12: "nue12",
  G: "g",
  rho: "rho",
  alphaTPar: "alpha_t_par",
  alphaTNor: "alpha_t_nor",
  betaPar: "beta_par",
  betaNor: "beta_nor",
  RParTen: "r_par_ten",
  RParCom: "r_par_com",
  RNorTen: "r_nor_ten",
  RNorCom: "r_nor_com",
  RShear: "r_shear",
  phi: "phi",
};
const TEXTS = ["fibreType", "fibreName", "matrixType", "matrixName", "source", "basis", "condition"];
const TYPES = { "-1": "unknown", 0: "ud", 1: "fabric", 2: "ncf" };
const plain = (text) =>
  text
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&quot;", '"')
    .replaceAll("&apos;", "'")
    .replaceAll("&amp;", "&");

const ncamp = [];
const xml = readFileSync(NCAMP, "utf8");
for (const [, attributes, body] of xml.matchAll(/<material ([^>]*)>([\s\S]*?)<\/material>/g)) {
  const material = { name: plain(attributes.match(/name="([^"]*)"/)[1]) };
  for (const [, tag, raw] of body.matchAll(/<(\w+)>([^<]*)<\/\1>/g)) {
    if (tag in ELEMENTS) {
      const value = Number(raw);
      if (raw.trim() === "" || !Number.isFinite(value)) throw new Error(`<${tag}>${raw} ist keine Zahl`);
      material[ELEMENTS[tag]] = value;
    } else if (TEXTS.includes(tag)) {
      material[tag] = plain(raw.trim());
    } else if (tag === "type") {
      material.kind = TYPES[raw.trim()];
      if (!material.kind) throw new Error(`unbekannte Materialart ${raw}`);
    } else {
      throw new Error(`unbekanntes Element <${tag}> in ncamp.elamx`);
    }
  }
  if (!material.basis) throw new Error(`${material.name}: basis fehlt`);
  ncamp.push(material);
}
const EXPECTED_NCAMP = 23;
if (ncamp.length !== EXPECTED_NCAMP) {
  throw new Error(`${ncamp.length} NCAMP-Datensätze gefunden, ${EXPECTED_NCAMP} erwartet`);
}

const REQUIRED = [
  ...Object.values(NUMBERS),
  ...Object.values(STRINGS),
  "phi",
  "kind",
];

const materials = [...entries.entries()]
  .sort((a, b) => Number(a[0]) - Number(b[0]))
  .map(([, m]) => m)
  .concat(ncamp);
for (const [index, m] of materials.entries()) {
  for (const field of REQUIRED) {
    if (m[field] === undefined) throw new Error(`Material ${index}: ${field} fehlt`);
  }
}

// Java prints doubles at full precision, which is where values like
// 1.6000000000000003E-9 come from. They are written out as JavaScript renders
// the same double - a different spelling of the identical number. Rounding
// here would be a second opinion, and this is a transcription.
const num = (v) => String(v);

const body = materials
  .map(
    (m) => `  {
    name: ${JSON.stringify(m.name)},
    fibreType: ${JSON.stringify(m.fibreType)},
    fibreName: ${JSON.stringify(m.fibreName)},
    matrixType: ${JSON.stringify(m.matrixType)},
    matrixName: ${JSON.stringify(m.matrixName)},
    phi: ${num(m.phi)},
    kind: ${JSON.stringify(m.kind)},
    source: ${JSON.stringify(m.source)},
    basis: ${JSON.stringify(m.basis ?? "")},
    condition: ${JSON.stringify(m.condition)},
    properties: {
${Object.values(NUMBERS)
  .map((field) => `      ${field}: ${num(m[field])},`)
  .join("\n")}
    },
  },`,
  )
  .join("\n");

const out = `// GENERATED by web/scripts/generate-material-catalog.mjs from
// MaterialDataBase.java and ncamp.elamx in eLamX2/MaterialDatabase/src/de/
// elamx/materialdb. Do not edit by hand - see the script for why it exists.
//
// eLamX's bundled catalogue: ${entries.size} plies from the literature and ${ncamp.length} mean values
// from the public NCAMP reports, each named after its fibre and matrix. The numbers are transcribed exactly, full
// floating-point noise included, so a value here can be diffed against the
// original line for line.
//
// Units are the app's own throughout, which are also the original's: MPa for
// the moduli and strengths, 1/K for the expansion coefficients, t/mm^3 for the
// density. A zero expansion coefficient or strength means that the source gives
// none.

/** What a strength stands for: a mean, an A or B basis value, or not known. */
export type CatalogBasis = "mean" | "A" | "B" | "";

/** How the reinforcement is laid up, from ExtendedDefaultMaterial's constants. */
export type CatalogKind = "ud" | "fabric" | "ncf" | "unknown";

export interface CatalogMaterial {
  /** eLamX's own name, built as \`fibreType-'fibreName' | matrixType-'matrixName'\`. */
  name: string;
  fibreType: string;
  fibreName: string;
  matrixType: string;
  matrixName: string;
  /** Fibre volume fraction in percent. Zero where the source gave none. */
  phi: number;
  kind: CatalogKind;
  /** Where the values come from. */
  source: string;
  basis: CatalogBasis;
  /** The climate they were measured in. */
  condition: string;
  /** The ply properties, under the names the app's own Material uses. */
  properties: {
    e_par: number;
    e_nor: number;
    nue12: number;
    g: number;
    rho: number;
    alpha_t_par: number;
    alpha_t_nor: number;
    beta_par: number;
    beta_nor: number;
    r_par_ten: number;
    r_par_com: number;
    r_nor_ten: number;
    r_nor_com: number;
    r_shear: number;
  };
}

export const MATERIAL_CATALOG: CatalogMaterial[] = [
${body}
];
`;

writeFileSync(TARGET, out);
console.log(`materialCatalog.ts geschrieben: ${materials.length} Materialien`);
