import { describe, expect, it } from "vitest";
import { adoptFromCatalog } from "./catalogImport";
import { defaultMaterial } from "./constants";
import { MATERIAL_CATALOG } from "./materialCatalog";
import { catalogName, originOf } from "./materialOrigin";

const adopt = (index: number) => adoptFromCatalog([MATERIAL_CATALOG[index]], [], (n) => n)[0];

describe("where a material's values come from", () => {
  it("knows the source of every entry it took over", () => {
    MATERIAL_CATALOG.forEach((entry, i) => {
      expect(originOf(adopt(i)), entry.name).toMatchObject({ source: entry.source, basis: entry.basis, condition: entry.condition });
    });
  });

  it("finds the entry by its values when the file kept no notes", () => {
    const { notes: _, ...material } = adopt(40) as ReturnType<typeof adopt> & { notes: unknown };
    expect(originOf(material)?.entry).toBe(MATERIAL_CATALOG[40]);
  });

  it("does not claim the entry for a changed value", () => {
    const changed = { ...adopt(40), e_par: 1 };
    expect(originOf(changed)).toMatchObject({ entry: null, source: MATERIAL_CATALOG[40].source });
    expect(originOf(defaultMaterial())).toBeNull();
  });

  it("names an entry like eLamX does", () => {
    const ncamp = MATERIAL_CATALOG[33];
    expect(catalogName(ncamp)).toMatch(/\[.+, (mean|Mittelwert)\]$/);
    expect(catalogName(MATERIAL_CATALOG[0])).toBe("C-'(HM)' | EP-'-' [RT]");
    const names = MATERIAL_CATALOG.slice(33).map(catalogName);
    expect(new Set(names).size).toBe(names.length);
  });
});
