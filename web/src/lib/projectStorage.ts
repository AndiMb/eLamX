// Where the project lies in the browser: localStorage, a key per laminate and
// calculation - with the two things localStorage does not do by itself.
//
// - Replacing the project is all or nothing. It is written once the new one
//   is known to fit; until then, and if it does not, the old one stays.
// - Two windows share one project. Which one it is stands under a key of its
//   own: a window whose project another one has replaced changes nothing until
//   it has taken over the new one, or it would write the laminates of the one
//   into the other.
import { createJSONStorage } from "jotai/utils";

const PROJECT_KEY = "elamx.project.id";
const PROBE_KEY = "elamx.probe";
export const LAMINATE_PREFIX = "elamx.laminate.";
export const LAMINATE_IDS_KEY = "elamx.laminateIds";

type Watcher = (value: string | null) => void;
const watchers = new Map<string, Set<Watcher>>();
const takeovers = new Set<() => void>();

/** What a replacement has changed so far, null for a key that goes. */
let pending: Map<string, string | null> | null = null;

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    // Blocked site data: nothing is stored.
    return null;
  }
}

/** Which project this window shows; "" before the first one was opened. */
let shown = read(PROJECT_KEY) ?? "";
export const shownProject = () => shown;

function replacedElsewhere(): boolean {
  const stored = read(PROJECT_KEY);
  return stored !== null && stored !== shown;
}

function getItem(key: string): string | null {
  const changed = pending?.get(key);
  return changed === undefined ? read(key) : changed;
}

/** Whether there is anything under a key. */
export const isStored = (key: string) => getItem(key) !== null;

const strings = {
  getItem,
  setItem(key: string, value: string) {
    if (pending) pending.set(key, value);
    else if (!replacedElsewhere()) localStorage.setItem(key, value);
  },
  removeItem(key: string) {
    if (pending) pending.set(key, null);
    else if (!replacedElsewhere()) localStorage.removeItem(key);
  },
  /** Hears of what other windows change - as it is stored by now, not as it
   *  was when they changed it: this window may have written since. */
  subscribe(key: string, watcher: Watcher) {
    const known = watchers.get(key) ?? new Set();
    watchers.set(key, known.add(watcher));
    return () => void known.delete(watcher);
  },
};

/** The storage of everything that belongs to the project. */
export const projectStorage = <T>() => createJSONStorage<T>(() => strings);

const tell = (key: string) => watchers.get(key)?.forEach((watcher) => watcher(read(key)));

/** Takes over the project another window has opened, if one has. */
export function takeOverProject(): boolean {
  if (!replacedElsewhere()) return false;
  shown = read(PROJECT_KEY) ?? "";
  [...watchers.keys()].forEach(tell);
  takeovers.forEach((listener) => listener());
  return true;
}

export function onProjectTakenOver(listener: () => void): () => void {
  takeovers.add(listener);
  return () => void takeovers.delete(listener);
}

if (typeof window !== "undefined" && typeof window.addEventListener === "function") {
  window.addEventListener("storage", (event) => {
    if (event.storageArea !== localStorage) return;
    if (event.key === null) return [...watchers.keys()].forEach(tell);
    // The parts of another project mean nothing before all of it is there.
    if (takeOverProject() || event.key === PROJECT_KEY) return;
    tell(event.key);
    if (event.key.startsWith(LAMINATE_PREFIX) && !isStored(event.key)) tell(LAMINATE_IDS_KEY);
  });
}

/**
 * Runs `write`, which replaces what is shown and stored by the project `id`,
 * and stores all of it or nothing. If it does not fit, `takeBack` puts back
 * what is shown, and the error goes on to the caller.
 */
export function replaceProject(id: string, write: () => void, takeBack: () => void) {
  if (pending) return write();
  pending = new Map();
  try {
    try {
      write();
      // Last, for the windows that hear of it.
      pending.delete(PROJECT_KEY);
      pending.set(PROJECT_KEY, id);
      store(pending);
      shown = id;
    } catch (error) {
      takeBack();
      throw error;
    }
  } finally {
    pending = null;
  }
}

function store(changes: Map<string, string | null>) {
  const before = new Map([...changes.keys()].map((key) => [key, localStorage.getItem(key)]));
  const changed = [...changes].filter(([key, value]) => before.get(key) !== value);
  const length = (value: string | null | undefined) => value?.length ?? 0;
  const growth = changed.reduce((sum, [key, value]) => sum + length(value) - length(before.get(key)) + (before.get(key) === null ? key.length : 0), 0);
  if (growth > 0) {
    // Whether it fits is found out beside the old project, not in its place.
    // With the text itself, as a browser may store it compressed.
    try {
      localStorage.setItem(PROBE_KEY, changed.map(([, value]) => value ?? "").join("").slice(0, growth));
    } finally {
      localStorage.removeItem(PROBE_KEY);
    }
  }
  const put = (entries: Iterable<[string, string | null]>) => {
    const list = [...entries];
    // What goes makes room for what comes.
    for (const [key, value] of list) if (value === null) localStorage.removeItem(key);
    for (const [key, value] of list) if (value !== null) localStorage.setItem(key, value);
  };
  try {
    put(changed);
  } catch (error) {
    for (const [key] of changed) localStorage.removeItem(key);
    put(changed.map(([key]) => [key, before.get(key) ?? null]));
    throw error;
  }
}
