// Where the values of a material come from, as far as the project knows.
import { MATERIAL_CATALOG, type CatalogBasis, type CatalogMaterial } from "./materialCatalog";
import type { MaterialDto } from "./types";
import { t, type MessageKey } from "../i18n";

export interface MaterialOrigin {
  /** The entry of the database with exactly these values. */
  entry: CatalogMaterial | null;
  source: string;
  basis: CatalogBasis;
  condition: string;
}

/** What a material taken from the database keeps beside its values. A project
 *  file of a version that does not know these notes comes without them. */
interface Notes {
  notes?: Partial<Record<string, string>>;
}

export const BASIS_KEYS: Record<CatalogBasis, MessageKey> = {
  mean: "materialPage.basis.mean",
  A: "materialPage.basis.A",
  B: "materialPage.basis.B",
  "": "materialPage.basis.unknown",
};

export function originNotes(entry: CatalogMaterial): Record<string, string> {
  const { source, basis, condition } = entry;
  return Object.fromEntries(Object.entries({ source, basis, condition }).filter(([, text]) => text !== ""));
}

const isBasis = (text: string): text is CatalogBasis => text in BASIS_KEYS;

export function originOf(material: MaterialDto): MaterialOrigin | null {
  const notes = (material as Notes).notes;
  const same = MATERIAL_CATALOG.filter((entry) =>
    Object.entries(entry.properties).every(([key, value]) => material[key as keyof MaterialDto] === value),
  );
  const entry = same.find((e) => e.source === notes?.source) ?? same[0] ?? null;
  if (entry) return { entry, source: entry.source, basis: entry.basis, condition: entry.condition };
  if (!notes?.source) return null;
  const basis = notes.basis ?? "";
  return { entry: null, source: notes.source, basis: isBasis(basis) ? basis : "", condition: notes.condition ?? "" };
}

/** An entry's name in a project, as eLamX builds it: with the test condition
 *  and the strength basis, which tell the entries of one prepreg apart. */
export function catalogName(entry: CatalogMaterial): string {
  const origin = [entry.condition, entry.basis && t(BASIS_KEYS[entry.basis])].filter(Boolean).join(", ");
  return origin ? `${entry.name} [${origin}]` : entry.name;
}
