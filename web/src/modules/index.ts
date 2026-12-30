import { clt } from "./clt";
import { lastPlyFailure } from "./lastPlyFailure";
import { buckling } from "./buckling";
import { deformation } from "./deformation";
import { vibration } from "./vibration";
import { cutout } from "./cutout";
import { pressureVessel } from "./pressureVessel";
import { springIn } from "./springIn";
import { laminateFailure } from "./laminateFailure";
import { exportModule } from "./export";
import { boltedJoint } from "./boltedJoint";
import { bondedJoint } from "./bondedJoint";
import { profile } from "./profile";
import { carpetPlot } from "./carpetPlot";
import { failureBody } from "./failureBody";
import { optimization } from "./optimization";
import { compare } from "./compare";
import { sandwich } from "./sandwich";
import { draping } from "./draping";
import { testEvaluation } from "./testEvaluation";
import { MODULE_REGISTRY, modulesOfScope, type ModuleDefinition, type ModuleScope, type ModuleType } from "../lib/moduleRegistry";
import type { LaminateModule, MaterialModule, ModuleView, ProjectModule } from "./types";

export type { LaminateModule, MaterialModule, ModuleView, ProjectModule } from "./types";

export const MODULE_VIEWS: Record<ModuleType, ModuleView> = {
  clt,
  lastPlyFailure,
  buckling,
  deformation,
  vibration,
  cutout,
  pressureVessel,
  springIn,
  laminateFailure,
  export: exportModule,
  boltedJoint,
  bondedJoint,
  profile,
  carpetPlot,
  failureBody,
  optimization,
  compare,
  sandwich,
  draping,
  testEvaluation,
};

/** Whether a module has anything to show, and so may be listed. */
export function isAvailable(id: ModuleType): boolean {
  return MODULE_VIEWS[id].Content !== null;
}

/** The modules of one scope that can be opened, in registry order. */
export function availableModules(scope: ModuleScope): ModuleDefinition[] {
  return modulesOfScope(scope).filter((mod) => isAvailable(mod.id));
}

type ViewOf = { laminate: LaminateModule; material: MaterialModule; project: ProjectModule };

/** The module an address names, if there is one of that scope to open. */
export function openableModule<S extends ModuleScope>(
  scope: S,
  id: string | undefined,
): { definition: ModuleDefinition; view: ViewOf[S] } | null {
  if (!id || !(id in MODULE_REGISTRY)) return null;
  const view = MODULE_VIEWS[id as ModuleType];
  if (view.scope !== scope || view.Content === null) return null;
  return { definition: MODULE_REGISTRY[id as ModuleType], view: view as ViewOf[S] };
}
