import { describe, expect, it } from "vitest";
import { elamx } from "./wasm";
import { blockScale, formatMatrixEntry } from "./numberFormat";
import { defaultMaterial } from "./constants";
import { buildCltRequest, laminateDtoOf } from "../store/derivedAtoms";
import { defaultLaminateConfig } from "../store/laminateAtoms";
import type { CltResponse } from "./types";

// Where the line between the arithmetic's noise and a real small coupling
// lies, measured on the core's own matrices.
const material = { ...defaultMaterial(), id: "m" };

async function abdOf(angles: number[], symmetric: boolean, thickness = 0.125) {
  const config = defaultLaminateConfig("l", "L", "m");
  config.layers = angles.map((angle, i) => ({ ...config.layers[0], id: `${i}`, angle, thickness }));
  config.symmetric = symmetric;
  const request = buildCltRequest(laminateDtoOf(config), { m: material }, config.loadCases[0]);
  return (JSON.parse(await elamx.compute_clt(JSON.stringify(request))) as CltResponse).abd;
}
const shown = (abd: number[][], i: number, j: number) => formatMatrixEntry(abd[i][j], blockScale(abd, i, j), 3, "en");

describe("small entries of the ABD matrix", () => {
  const layups: [string, number[]][] = [
    ["quasi-isotropic", [0, 45, -45, 90]],
    ["±30", [30, -30, -30, 30]],
    ["±17.3", [17.3, -17.3, 61.1, -61.1]],
    ["thick", Array.from({ length: 60 }, (_, i) => (i % 2 ? 37 : -37))],
  ];
  it.each(layups)("shows no coupling where %s has none", async (_name, angles) => {
    for (const thickness of [0.05, 0.125, 1]) {
      const abd = await abdOf(angles, true, thickness);
      for (let i = 0; i < 3; i++) for (let j = 3; j < 6; j++) expect(shown(abd, i, j)).toBe("0.0");
      expect([shown(abd, 0, 2), shown(abd, 1, 2)]).toEqual(["0.0", "0.0"]);
    }
  });

  it("shows one that a millionth of a degree causes", async () => {
    const abd = await abdOf([1e-6, 90], true);
    expect(abd[0][2]).not.toBe(0);
    expect(shown(abd, 0, 2)).not.toBe("0.0");
    expect(shown(abd, 0, 2)).toMatch(/E-/);
  });
});
