/** Whether a pressure vessel has any of the values that make it a tube: more
 *  loads than its pressure, or the length its buckling depends on. */
export const isTube = (input: object) =>
  ["axial_force", "bending_moment", "torque", "length", "end_caps"].some((key) => (input as Record<string, unknown>)[key] !== undefined);
