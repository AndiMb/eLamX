import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import type { PressureVesselInput } from "./generated/PressureVesselInput";
import type { TubeResult } from "./generated/TubeResult";
import { laminateDtoOf } from "../store/derivedAtoms";
import { hasEndCaps, isTube, withTubeField } from "./isTube";
import { importProject } from "./projectFile";
import { elamx } from "./wasm";

const VESSEL: PressureVesselInput = { pressure: 10, radius: 50, radius_type: "Mean" };

it("has end caps until somebody takes them off, as the core has", async () => {
  const project = await importProject(
    readFileSync(fileURLToPath(new URL("../../../elamx-core/core/tests/golden/java/tubeexample1.elamx", import.meta.url)), "utf8"),
  );
  const materials = Object.fromEntries(project.materials.map((m) => [m.id, m]));
  const axial = async (input: object) => {
    const request = { laminate: laminateDtoOf(project.laminates[0]), materials, input };
    return (JSON.parse(await elamx.compute_tube(JSON.stringify(request))) as TubeResult).tension.loads.n_x;
  };
  const closed = withTubeField(VESSEL, "length", 1000);
  expect(hasEndCaps(closed)).toBe(true);
  expect(await axial(closed)).toBeCloseTo((10 * 50) / 2, 6);
  const open = withTubeField(closed, "end_caps", false);
  expect(hasEndCaps(open)).toBe(false);
  expect(await axial(open)).toBeCloseTo(0, 6);
  expect(withTubeField(open, "end_caps", true)).toEqual(closed);
});

it("is a tube where the core says so", () => {
  expect(isTube(VESSEL)).toBe(false);
  expect(isTube(withTubeField(VESSEL, "torque", 5))).toBe(true);
  expect(isTube(withTubeField(VESSEL, "end_caps", false))).toBe(true);
  expect(isTube({ ...VESSEL, end_caps: true })).toBe(false);
  expect(isTube({ ...VESSEL, axial_force: 0 })).toBe(false);
});
