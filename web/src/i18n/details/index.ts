// The texts of the detail calculations: joints, profiles, notched strength,
// tubes, tests and the rest.
//
// They are not in the app's catalog, which every start loads: only pages that
// are fetched when they are opened may import this file. Its translate function
// knows the app's keys as well, so a page needs just this one.
import { useCallback } from "react";
import { fillTemplate, translate, useLocale, type Locale, type MessageKey, type MessageParams } from "..";
import * as messages from "./messages";
import * as pages from "./pages";
import * as windows from "./windows";

const en = { ...messages.en, ...windows.en, ...pages.en };
export type DetailKey = keyof typeof en;
export const DETAIL_CATALOGS: Record<Locale, Record<DetailKey, string>> = {
  en,
  de: { ...messages.de, ...windows.de, ...pages.de },
};

export type DetailT = (key: DetailKey | MessageKey, params?: MessageParams) => string;

export function translateDetail(locale: Locale, key: DetailKey | MessageKey, params?: MessageParams): string {
  return key in en
    ? fillTemplate(locale, DETAIL_CATALOGS[locale][key as DetailKey], params)
    : translate(locale, key as MessageKey, params);
}

export function useDetailT(): DetailT {
  const locale = useLocale();
  return useCallback((key, params) => translateDetail(locale, key, params), [locale]);
}
