// Which of a page's calculations its raw data are about.
import type { RawSource } from "../modules/types";
import type { elamx } from "./wasm";

type Entry = keyof typeof elamx;
export type Besides = NonNullable<Extract<RawSource, { entry: Entry }>["also"]>[number];

/** What was chosen; otherwise the one the page's result is from, and where
 *  that has no result another one that has: a page can show a result of one
 *  calculation while the other is not possible. */
export function rawChoice(page: Entry, also: readonly Besides[], chosen: string | null, hasResult: (entry: Entry) => boolean): Entry {
  const instead = also.find((a) => a.instead);
  if (instead) return instead.entry;
  const all = [...also.filter((a) => a.first).map((a) => a.entry), page, ...also.filter((a) => !a.first).map((a) => a.entry)];
  return all.find((entry) => entry === chosen) ?? all.find(hasResult) ?? all[0];
}
