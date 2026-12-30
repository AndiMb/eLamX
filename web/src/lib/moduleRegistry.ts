// A plain object, not a plugin loader: this is a single bundled app with a
// small, known set of calculation modules (unlike Java eLamX's
// Lookup/NetBeans-module plugin mechanism, which existed to let separately
// deployed .nbm files register new module types at runtime - not a
// constraint this app has). What a module is called and what it is about
// stands here; what it shows is in ../modules/<id>.ts, and one without
// content there appears nowhere. The project tree, the menus that add a
// calculation and the touch shell's tabs all render from the two, so filling
// in a module's file is all it takes.
import type { LucideIcon } from "lucide-react";
import {
  AudioWaveform,
  Blend,
  Bolt,
  Calculator,
  CircleDashed,
  Columns3,
  Cylinder,
  Diamond,
  FileOutput,
  FlaskConical,
  Grid2x2,
  Globe,
  Layers2,
  Ruler,
  Sandwich,
  Shapes,
  Spline,
  Target,
  TriangleRight,
  Waves,
} from "lucide-react";
import type { MessageKey } from "../i18n";

export type ModuleType =
  | "clt"
  | "buckling"
  | "deformation"
  | "vibration"
  | "springIn"
  | "cutout"
  | "lastPlyFailure"
  | "pressureVessel"
  | "carpetPlot"
  | "failureBody"
  | "laminateFailure"
  | "optimization"
  | "export"
  | "compare"
  | "sandwich"
  | "draping"
  | "boltedJoint"
  | "bondedJoint"
  | "profile"
  | "testEvaluation";

/**
 * What a module is ABOUT. The original has modules at four levels and this
 * registry knew only one, which is why a material could have no modules at all
 * and the comparison surface had to be a route of its own.
 *
 * - `laminate`: the classic case, a calculation on one stack.
 * - `material`: about the material itself, whatever laminates use it.
 * - `project`: about several laminates at once.
 */
export type ModuleScope = "laminate" | "material" | "project";

export interface ModuleDefinition {
  id: ModuleType;
  scope: ModuleScope;
  labelKey: MessageKey;
  icon: LucideIcon;
  /** One-line beginner-facing description, shown in the menu that adds one. */
  descriptionKey: MessageKey;
  /** Heading it stands under in the menu that adds one, for all but the
   *  calculations every laminate can have. */
  groupKey?: MessageKey;
}

// The order is the order of eLamX's toolbar, so that a list of calculations
// reads the same in both programs.
export const MODULE_REGISTRY: Record<ModuleType, ModuleDefinition> = {
  clt: {
    id: "clt",
    scope: "laminate",
    labelKey: "module.clt.label",
    icon: Calculator,
    descriptionKey: "module.clt.description",
  },
  lastPlyFailure: {
    id: "lastPlyFailure",
    scope: "laminate",
    labelKey: "module.lastPlyFailure.label",
    icon: Layers2,
    descriptionKey: "module.lastPlyFailure.description",
  },
  buckling: {
    id: "buckling",
    scope: "laminate",
    labelKey: "module.buckling.label",
    icon: Waves,
    descriptionKey: "module.buckling.description",
  },
  deformation: {
    id: "deformation",
    scope: "laminate",
    labelKey: "module.deformation.label",
    icon: Spline,
    descriptionKey: "module.deformation.description",
  },
  vibration: {
    id: "vibration",
    scope: "laminate",
    labelKey: "module.vibration.label",
    icon: AudioWaveform,
    descriptionKey: "module.vibration.description",
  },
  cutout: {
    id: "cutout",
    scope: "laminate",
    labelKey: "module.cutout.label",
    icon: CircleDashed,
    descriptionKey: "module.cutout.description",
  },
  pressureVessel: {
    id: "pressureVessel",
    scope: "laminate",
    labelKey: "module.pressureVessel.label",
    icon: Cylinder,
    descriptionKey: "module.pressureVessel.description",
  },
  springIn: {
    id: "springIn",
    scope: "laminate",
    labelKey: "module.springIn.label",
    icon: TriangleRight,
    descriptionKey: "module.springIn.description",
  },
  laminateFailure: {
    id: "laminateFailure",
    scope: "laminate",
    labelKey: "module.laminateFailure.label",
    icon: Globe,
    descriptionKey: "module.laminateFailure.description",
  },
  export: {
    id: "export",
    scope: "laminate",
    labelKey: "module.export.label",
    icon: FileOutput,
    descriptionKey: "module.export.description",
  },
  carpetPlot: {
    id: "carpetPlot",
    scope: "material",
    labelKey: "module.carpetPlot.label",
    icon: Grid2x2,
    descriptionKey: "module.carpetPlot.description",
  },
  failureBody: {
    id: "failureBody",
    scope: "material",
    labelKey: "module.failureBody.label",
    icon: Diamond,
    descriptionKey: "module.failureBody.description",
  },
  compare: {
    id: "compare",
    scope: "project",
    labelKey: "module.compare.label",
    icon: Columns3,
    descriptionKey: "module.compare.description",
  },
  optimization: {
    id: "optimization",
    scope: "project",
    labelKey: "module.optimization.label",
    icon: Target,
    descriptionKey: "module.optimization.description",
  },
  boltedJoint: {
    id: "boltedJoint",
    scope: "laminate",
    labelKey: "boltedJoint.label",
    icon: Bolt,
    descriptionKey: "boltedJoint.description",
    groupKey: "calculation.joints",
  },
  bondedJoint: {
    id: "bondedJoint",
    scope: "laminate",
    labelKey: "bondedJoint.label",
    icon: Blend,
    descriptionKey: "bondedJoint.description",
    groupKey: "calculation.joints",
  },
  profile: {
    id: "profile",
    scope: "laminate",
    labelKey: "profile.label",
    icon: Ruler,
    descriptionKey: "profile.description",
    groupKey: "calculation.joints",
  },
  sandwich: {
    id: "sandwich",
    scope: "project",
    labelKey: "sandwich.label",
    icon: Sandwich,
    descriptionKey: "sandwich.description",
  },
  draping: {
    id: "draping",
    scope: "project",
    labelKey: "draping.label",
    icon: Shapes,
    descriptionKey: "draping.description",
  },
  testEvaluation: {
    id: "testEvaluation",
    scope: "project",
    labelKey: "testEvaluation.label",
    icon: FlaskConical,
    descriptionKey: "testEvaluation.description",
  },
};

export const MODULE_LIST: ModuleDefinition[] = Object.values(MODULE_REGISTRY);

/** The modules of one scope, in registry order. */
export function modulesOfScope(scope: ModuleScope): ModuleDefinition[] {
  return MODULE_LIST.filter((mod) => mod.scope === scope);
}

/** Which of several calculations of a kind an address means, counted from 1. */
export const ENTRY_PARAM = "nr";

/**
 * Where a module lives. The owner id is the laminate or material the module is
 * about; a project module has none. `index` is for one of several calculations
 * of the kind; without it the page keeps the one that was open.
 */
export function modulePath(mod: ModuleDefinition, ownerId?: string, index?: number): string {
  if (index !== undefined) return `${modulePath(mod, ownerId)}?${ENTRY_PARAM}=${index + 1}`;
  switch (mod.scope) {
    case "laminate":
      return `/laminates/${ownerId}/modules/${mod.id}`;
    case "material":
      return `/materials/${ownerId}/modules/${mod.id}`;
    case "project":
      return `/modules/${mod.id}`;
  }
}
