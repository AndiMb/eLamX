import type { ComponentType } from "react";
import type { Getter } from "jotai";
import type { elamx } from "../lib/wasm";

/**
 * What a module shows - one file per module in this folder.
 *
 * The page, the head with the result, the raw data, the project tree and the
 * menus all go by it. While `Content` is null the module appears nowhere, and
 * its address says that there is no such module.
 */
export interface LaminateModule {
  scope: "laminate";
  Content: ComponentType<{ laminateId: string }> | null;
  /** The answer in one line, in the head of the page: a <ResultLine>. */
  Summary?: ComponentType<{ laminateId: string }>;
  /** The core call the raw data is shown of; without one, the ply
   *  calculation's. */
  raw?: {
    entry: keyof typeof elamx;
    /** The key the call is made with, where that is not the laminate's id. */
    slot?: (get: Getter, laminateId: string) => string;
  };
}

export interface MaterialModule {
  scope: "material";
  Content: ComponentType<{ materialId: string }> | null;
}

/** Brings its own level-one heading: there is no head above it. */
export interface ProjectModule {
  scope: "project";
  Content: ComponentType | null;
}

export type ModuleView = LaminateModule | MaterialModule | ProjectModule;
