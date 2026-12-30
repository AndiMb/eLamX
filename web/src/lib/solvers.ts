import type { SolverId } from "./types";

export const SOLVERS: { id: SolverId; label: string }[] = [
  { id: "nastran", label: "Nastran" },
  { id: "abaqus", label: "Abaqus" },
  { id: "ansys", label: "ANSYS" },
  { id: "ls_dyna", label: "LS-DYNA" },
];
