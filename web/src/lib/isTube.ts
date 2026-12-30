import type { PressureVesselInput } from "./generated/PressureVesselInput";

/** Whether a pressure vessel has any of the values that make it a tube: more
 *  loads than its pressure, the length its buckling depends on, or open ends.
 *  The core decides it the same way (`PressureVesselInput::is_tube`). */
export const isTube = (input: Partial<PressureVesselInput>) =>
  Boolean(input.axial_force || input.bending_moment || input.torque) || (input.length ?? null) !== null || !hasEndCaps(input);

export type TubeField = "axial_force" | "bending_moment" | "torque" | "length" | "end_caps";

/** An empty field, and end caps, are no value of the file: without any other
 *  it is an ordinary vessel again. */
export function withTubeField<T extends PressureVesselInput>(input: T, key: TubeField, value: number | boolean | null): T {
  const { [key]: _, ...rest } = input;
  return (value === null || (key === "end_caps" && value === true) ? rest : { ...rest, [key]: value }) as T;
}

/** A vessel is closed unless its file says otherwise. */
export const hasEndCaps = (input: { end_caps?: boolean }) => input.end_caps ?? true;
