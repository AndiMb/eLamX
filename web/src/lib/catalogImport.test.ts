import { describe, expect, it } from "vitest";
import { adoptFromCatalog } from "./catalogImport";
import { MATERIAL_CATALOG } from "./materialCatalog";

const withPhi = (name: string, phi: number) => `${name} (${phi})`;

describe("adoptFromCatalog", () => {
  it("keeps the catalogue's name and numbers, with the test condition", () => {
    const entry = MATERIAL_CATALOG[0];
    const [material] = adoptFromCatalog([entry], [], withPhi);
    expect(material.name).toBe(`${entry.name} [RT]`);
    expect(material.e_par).toBe(entry.properties.e_par);
  });

  it("names two of the same entry apart", () => {
    const entry = MATERIAL_CATALOG[0];
    const names = adoptFromCatalog([entry, entry], [{ name: `${entry.name} [RT]` }], withPhi).map((m) => m.name);
    expect(new Set([`${entry.name} [RT]`, ...names]).size).toBe(3);
  });
});
