// Whether the project can get lost in this browser, and what can be done.
//
// Everything lives in localStorage, and a browser may delete that. Two cases
// matter, and they are not the same:
//
// - Any browser that runs out of disk space deletes the sites used longest
//   ago, except those with persistent storage. That can be asked for.
// - Safari - and every browser on an iPhone or iPad, all of them built on it -
//   deletes what a site stored after seven days of use of the browser without
//   a visit. An app on the home screen is exempt.
//
// https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/
// https://webkit.org/blog/14403/updates-to-storage-policy/
// https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria
import { atom, getDefaultStore } from "jotai";
import { atomWithStorage, createJSONStorage } from "jotai/utils";
import { desktop } from "../desktop";
import { historyAtom } from "../history";

/** Null until the browser has answered, or where it cannot be asked. */
export const persistedAtom = atom<boolean | null>(null);

/** A change could not be stored: the browser's space for this site is full. */
export const storageFullAtom = atom(false);

/** Changes made in this visit, up to the few it takes to matter. */
export const changesAtom = atom((get) => Math.min(get(historyAtom)?.past.length ?? 0, CHANGES_THAT_MATTER));
/** Nobody needs to hear about losing one number they tried out. */
export const CHANGES_THAT_MATTER = 3;

export const warningSeenAtom = atomWithStorage<boolean>(
  "elamx.storageWarningSeen",
  false,
  createJSONStorage<boolean>(() => localStorage),
  { getOnInit: true },
);

/** Safari's engine, whatever the browser around it is called. */
export const isWebKit = () => typeof window !== "undefined" && "GestureEvent" in window;

/** Started from the home screen or as an installed app. */
export function isInstalled(): boolean {
  return (
    window.matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true
  );
}

/** Whether this browser deletes the project after a week without a visit. */
export const deletesAfterAWeek = () => !desktop() && isWebKit() && !isInstalled();

export async function askForPersistence(): Promise<void> {
  if (!navigator.storage?.persist) return;
  getDefaultStore().set(persistedAtom, await navigator.storage.persist());
}

export function isQuotaError(error: unknown): boolean {
  // Firefox has had a name of its own for it.
  return error instanceof DOMException && /^(QuotaExceededError|NS_ERROR_DOM_QUOTA_REACHED)$/.test(error.name);
}

export function watchStorage() {
  const store = getDefaultStore();
  const report = (error: unknown) => {
    if (isQuotaError(error)) store.set(storageFullAtom, true);
  };
  window.addEventListener("error", (event) => report(event.error));
  window.addEventListener("unhandledrejection", (event) => report(event.reason));

  // The desktop shell keeps its storage and refuses the question.
  if (desktop() || !navigator.storage?.persisted) return;
  void navigator.storage.persisted().then((persisted) => {
    store.set(persistedAtom, persisted);
    // Firefox puts the question to the reader, who should have asked for it -
    // there it is a button (see AboutDialog). The others decide by themselves.
    if (persisted || /\bFirefox\//.test(navigator.userAgent)) return;
    const ask = () => {
      if (store.get(changesAtom) === 0) return;
      stop();
      void askForPersistence().catch(() => {});
    };
    const stop = store.sub(changesAtom, ask);
    ask();
  });
}
