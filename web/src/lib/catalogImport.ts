// Taking entries of the material catalogue into a project - from the
// catalogue page and from the material picker of a laminate.
import { defaultMaterial } from "./constants";
import type { CatalogMaterial } from "./materialCatalog";
import { catalogName, originNotes } from "./materialOrigin";
import type { MaterialDto } from "./types";

/**
 * The chosen entries as materials of a project that has `existing` ones.
 *
 * A material is named like in eLamX, with test condition and strength basis
 * behind the name. That is still not unique - three entries are called
 * `C-'T300' | EP-'-' [RT]`. eLamX leaves the user with three identical rows
 * in its tree; here a name that would collide gains the one figure that
 * actually separates them, the fibre volume fraction. Only on a collision, so
 * a single pick still comes out under exactly the original's name.
 */
export function adoptFromCatalog(
  entries: readonly CatalogMaterial[],
  existing: readonly { name: string }[],
  withPhi: (name: string, phi: number) => string,
): MaterialDto[] {
  const taken = new Set(existing.map((m) => m.name));
  return entries.map((entry) => {
    const material = toMaterial(entry);
    material.name = unusedName(material.name, taken, (n) => withPhi(n, entry.phi));
    taken.add(material.name);
    return material;
  });
}

/**
 * A name nothing in the project uses yet.
 *
 * The fibre volume fraction is tried first because it is what usually tells
 * two same-named entries apart. Usually, not always: of the three
 * `C-'T300' | EP-'-'` entries two are both at 60%, differing only in their
 * stiffness, so a counter has to finish the job. Putting the stiffness in the
 * name instead would make it unreadable for a difference the user is about to
 * see on the material's own page anyway.
 */
function unusedName(base: string, taken: Set<string>, withPhi: (name: string) => string): string {
  if (!taken.has(base)) return base;
  const qualified = withPhi(base);
  if (!taken.has(qualified)) return qualified;
  for (let n = 2; ; n++) {
    const numbered = `${qualified} (${n})`;
    if (!taken.has(numbered)) return numbered;
  }
}

/**
 * A catalogue entry as a material of this project.
 *
 * Built on `defaultMaterial()` rather than from nothing, so the criterion
 * parameters (Puck's inclinations, Tsai-Wu's F12*, the max-strain limits) come
 * out at their defaults instead of zero - the catalogue has none, and the
 * original's `ExtendedDefaultMaterial` inherits them the same way.
 *
 * The two transverse shear moduli go the other way and come out ZERO, which
 * is not an oversight: the catalogue lists none, `DefaultMaterial` starts them
 * at 0.0, and the original's import leaves them there. Carrying the app's own
 * default across instead would be inventing a measurement.
 */
function toMaterial(entry: CatalogMaterial): MaterialDto {
  const material = {
    ...defaultMaterial(),
    id: crypto.randomUUID(),
    name: catalogName(entry),
    ...entry.properties,
    g13: 0,
    g23: 0,
    // Kept with the material, so that a project can say where its values are
    // from.
    notes: originNotes(entry),
  };
  return material;
}
