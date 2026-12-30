// The report dialog's state: the templates saved in the project, and the
// settings the dialog opens with.

import { projectStorage } from "../lib/projectStorage";
import { atom } from "jotai";
import { atomWithStorage } from "jotai/utils";
import { defaultReportTemplate, leftOutOf, storedSections, type ReportTemplate } from "../lib/report/model";
import type { ReportTemplate as FileReportTemplate } from "../lib/generated/ReportTemplate";

type Stored = ReportTemplate & { leftOut?: string[] };

const toStored = (template: ReportTemplate): Stored => ({ ...template, leftOut: leftOutOf(template.sections) });
const fromStored = ({ leftOut, ...template }: Stored): ReportTemplate => ({ ...template, sections: storedSections(template.sections, leftOut) });

/** The browser's storage, for one template or several. */
function storageOf<T, S>(write: (value: T) => S, read: (stored: S) => T) {
  const json = projectStorage<S | null>();
  // The same object for the same text, as jotai's own storage gives it.
  let last: { stored: S; value: T } | undefined;
  return {
    getItem: (key: string, initial: T): T => {
      const stored = json.getItem(key, null) as S | null;
      if (stored === null) return initial;
      if (last?.stored !== stored) last = { stored, value: read(stored) };
      return last.value;
    },
    setItem: (key: string, value: T) => json.setItem(key, write(value)),
    removeItem: json.removeItem,
    subscribe: (key: string, callback: (value: T) => void, initial: T) =>
      json.subscribe?.(key, (stored) => callback(stored === null ? initial : read(stored)), null) ?? (() => {}),
  };
}

const storage = storageOf<ReportTemplate[], Stored[]>((list) => list.map(toStored), (list) => list.map(fromStored));

/** Report templates saved under a name - part of the project, written to the
 *  file's `<webExtension>` and undone like any other edit. */
export const reportTemplatesAtom = atomWithStorage<ReportTemplate[]>("elamx.reportTemplates", [], storage, {
  getOnInit: true,
});

/** What the dialog shows when it opens: the last report's settings. A setting
 *  of this browser, not of the project. */
export const reportDraftAtom = atomWithStorage<ReportTemplate>(
  "elamx.reportDraft",
  defaultReportTemplate(),
  storageOf(toStored, fromStored),
  { getOnInit: true },
);

/** Whether the report dialog is open. */
export const reportDialogOpenAtom = atom(false);

/** A template as the file keeps it. */
export function toFileTemplate(template: ReportTemplate): FileReportTemplate {
  return {
    name: template.name,
    sections: template.sections,
    left_out: leftOutOf(template.sections),
    laminates: template.laminates,
    load_cases: template.loadCases,
    detail: template.detail,
    paper: template.paper,
    author: template.author,
    signature: template.signature,
  };
}

/** A template from the file. A section kind or a choice this build does not
 *  know is left out rather than guessed at; a part
 *  the template does not know is in. */
export function fromFileTemplate(template: FileReportTemplate): ReportTemplate {
  const defaults = defaultReportTemplate();
  return {
    name: template.name,
    sections: storedSections(template.sections, template.left_out),
    laminates: template.laminates,
    loadCases: template.load_cases === "all" ? "all" : "active",
    detail: template.detail === "derivation" ? "derivation" : "results",
    paper: template.paper === "letter" ? "letter" : defaults.paper,
    author: template.author,
    signature: template.signature,
  };
}
