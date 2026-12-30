import type { ComponentType } from "react";
import type { Getter } from "jotai";
import type { MessageKey } from "../i18n";
import type { elamx } from "../lib/wasm";

/** Where the raw data of a page comes from. */
export type RawSource =
  /** The last call of an entry point, which `compute_raw` is asked about. */
  | {
      entry: keyof typeof elamx;
      /** The key the call is made with, where that is not the owner's id. */
      slot?: (get: Getter, ownerId: string) => string;
      /** What the page calculates besides, for as long as it does. */
      also?: {
        entry: keyof typeof elamx;
        label: MessageKey;
        active: (get: Getter, ownerId: string) => boolean;
        /** Then the page's own calculation does not run. */
        instead?: boolean;
        /** Then this is shown first, as the result of the page is from it. */
        first?: boolean;
      }[];
    }
  /** For what is calculated outside the core's entry points: the same
   *  `RawData` as JSON, or null while there is no result. The function must
   *  stay the same one for as long as the result does. */
  | { ask: (get: Getter, ownerId: string) => (() => Promise<string>) | null };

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
  /** Without one the page shows the ply calculation's. */
  raw?: RawSource;
}

export interface MaterialModule {
  scope: "material";
  Content: ComponentType<{ materialId: string }> | null;
  raw?: RawSource;
}

/** Brings its own level-one heading: there is no head above it. */
export interface ProjectModule {
  scope: "project";
  Content: ComponentType | null;
  /** The owner's id is "" here. */
  raw?: RawSource;
}

export type ModuleView = LaminateModule | MaterialModule | ProjectModule;
