import { atom } from "jotai";
import { atomFamily } from "jotai-family";
import { lazyPage } from "../lib/lazyPage";
import { elamx } from "../lib/wasm";
import { ExportSummary } from "../components/ExportSummary";
import { cltRequestFamily } from "../store/derivedAtoms";
import type { LaminateModule } from "./types";

/** The page writes the layup down and calculates nothing: the raw data are
 *  those of the plies, asked for here as nothing on the page does. */
const pliesFamily = atomFamily((laminateId: string) =>
  atom((get) => {
    const request = JSON.stringify(get(cltRequestFamily(laminateId)));
    return { run: () => elamx.compute_raw("compute_clt", request, {}) };
  }),
);

export const exportModule: LaminateModule = {
  scope: "laminate",
  Content: lazyPage(() => import("../components/ExportModuleContent").then((m) => m.ExportModuleContent)),
  Summary: ExportSummary,
  raw: { ask: (get, laminateId) => get(pliesFamily(laminateId)).run },
};
