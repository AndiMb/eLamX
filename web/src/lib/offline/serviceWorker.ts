// The page's side of the service worker (sw/sw.js): whether eLamX is stored
// for use without a network, and whether a new version waits.
//
// A new version never takes over by itself. It would mean reloading a page
// somebody is working on, and the reader should know which version a number
// came from. So it is offered, and stays offered until it is accepted or every
// window has been closed.
import { atom, getDefaultStore } from "jotai";
import { desktop } from "../desktop";

export type OfflineState =
  /** No service worker here: the desktop program, which needs none, the dev
   *  server, or a page that did not come over https. */
  | "unavailable"
  | "storing"
  | "ready"
  /** The files could not all be stored; the next visit tries again. */
  | "failed";

const possible = () => import.meta.env.PROD && !desktop() && typeof navigator !== "undefined" && "serviceWorker" in navigator;

// A page that a worker answered for has been stored whole.
export const offlineStateAtom = atom<OfflineState>(
  !possible() ? "unavailable" : navigator.serviceWorker.controller ? "ready" : "storing",
);

/** `waiting`: stored and ready to take over. `elsewhere`: it already has, in
 *  another window, and this one still runs on the version before. */
export type UpdateState = null | "waiting" | "elsewhere";
export const updateStateAtom = atom<UpdateState>(null);

const CHECK_EVERY_MS = 60 * 60 * 1000;

/** What this page was built as, to compare with what the worker holds. */
function ownRelease(): string | null {
  return document.querySelector<HTMLMetaElement>('meta[name="elamx-release"]')?.content ?? null;
}

function releaseOf(worker: ServiceWorker): Promise<string | null> {
  return new Promise((resolve) => {
    const channel = new MessageChannel();
    const timer = setTimeout(() => resolve(null), 3000);
    channel.port1.onmessage = ({ data }) => {
      clearTimeout(timer);
      resolve(typeof data === "string" ? data : null);
    };
    worker.postMessage("release", [channel.port2]);
  });
}

let registration: ServiceWorkerRegistration | null = null;
let accepted = false;

export function registerOffline() {
  if (!possible()) return;
  void connect().catch((error: unknown) => {
    console.error(error);
    getDefaultStore().set(offlineStateAtom, "failed");
  });
}

async function connect() {
  const store = getDefaultStore();
  const container = navigator.serviceWorker;
  const compare = async () => {
    const release = container.controller && (await releaseOf(container.controller));
    if (release && release !== ownRelease()) store.set(updateStateAtom, "elsewhere");
  };

  container.addEventListener("controllerchange", () => {
    if (accepted) {
      location.reload();
      return;
    }
    void compare();
  });

  const reg = await container.register(new URL("sw.js", document.baseURI), { updateViaCache: "none" });
  registration = reg;

  const follow = (worker: ServiceWorker | null) => {
    if (!worker) return;
    const look = () => void settle(reg, worker);
    worker.addEventListener("statechange", look);
    look();
  };
  reg.addEventListener("updatefound", () => follow(reg.installing));
  follow(reg.installing);
  follow(reg.waiting);
  follow(reg.active);
  // Another window can have switched while this one was still loading.
  if (!reg.installing && !reg.waiting) void compare();

  // An installed app can stay open for weeks.
  let checked = Date.now();
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState !== "visible" || Date.now() - checked < CHECK_EVERY_MS) return;
    checked = Date.now();
    // Without a network there is nothing to find, and nothing to report.
    reg.update().catch(() => {});
  });
}

async function settle(reg: ServiceWorkerRegistration, worker: ServiceWorker) {
  const store = getDefaultStore();
  switch (worker.state) {
    case "installed":
      // With no version before it, it takes over at once.
      if (!reg.active) return;
      // The page itself can be the new version, loaded past the stored one.
      if ((await releaseOf(worker)) === ownRelease()) worker.postMessage("take over");
      else store.set(updateStateAtom, "waiting");
      return;
    case "activated":
      store.set(offlineStateAtom, "ready");
      worker.postMessage("started");
      return;
    case "redundant":
      // Replaced by a newer one, or it could not store everything.
      if (!reg.active) store.set(offlineStateAtom, "failed");
  }
}

/** Starts the new version. The project is stored with every change, so the
 *  reload finds it as it is; what is being typed is taken over first. */
export function acceptUpdate() {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  const waiting = registration?.waiting;
  if (!waiting) {
    location.reload();
    return;
  }
  accepted = true;
  waiting.postMessage("take over");
}
