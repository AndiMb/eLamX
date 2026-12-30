// Several analyses of one kind, on a laminate or in the project.
//
// eLamX hangs any number of buckling analyses under a laminate; this app had
// one of each and carried the rest of a file along unseen. A module's page
// need not know: it reads and writes `bucklingInputFamily(laminateId)`, which
// is whichever analysis is open - as `activeLoadCaseFamily` is for load cases.
//
// Two places they are kept. The seven kinds that existed before have their
// first analysis under a storage key of its own and further ones in the
// laminate's `carryOver`, where opening a file always put them; so nothing
// stored changes shape, and saving, undo and duplicating see them already.
// Newer kinds are plain lists (see ./analyses).
import { atom, type Getter, type Setter, type WritableAtom } from "jotai";
import { atomWithStorage, createJSONStorage, RESET } from "jotai/utils";
import { atomFamily } from "jotai-family";
import type { ModuleType } from "../lib/moduleRegistry";
import { laminateConfigFamily, type CarryOver, type LaminateConfig } from "./laminateAtoms";
import { LISTED_KINDS, type AnalysisEntry, type ListedKind } from "./analyses";

export type { AnalysisEntry } from "./analyses";

/** Where the seven older kinds keep the first analysis' name, what the file
 *  has on it beyond its input, and the rest. */
export const CARRIED = {
  lastPlyFailure: { name: "lastPlyFailureName", unknown: "lastPlyFailureUnknown", extras: "extraLastPlyFailures" },
  buckling: { name: "bucklingName", unknown: "bucklingUnknown", extras: "extraBucklings" },
  deformation: { name: "deformationName", unknown: "deformationUnknown", extras: "extraDeformations" },
  vibration: { name: "vibrationName", unknown: "vibrationUnknown", extras: "extraVibrations" },
  cutout: { name: "cutoutName", unknown: "cutoutUnknown", extras: "extraCutouts" },
  pressureVessel: { name: "pressureVesselName", unknown: "pressureVesselUnknown", extras: "extraPressureVessels" },
  springIn: { name: "springInName", unknown: "springInUnknown", extras: "extraSpringIns" },
} as const satisfies Partial<Record<ModuleType, { name: keyof CarryOver; unknown: keyof CarryOver; extras: keyof CarryOver }>>;

export type CarriedKind = keyof typeof CARRIED;
export const CARRIED_KINDS = Object.keys(CARRIED) as CarriedKind[];

/** An input atom: a value, a function of the previous one, or RESET. */
type InputAtom<T> = WritableAtom<T, [T | typeof RESET | ((previous: T) => T | typeof RESET)], void>;
type InputFamily<T> = ((id: string) => InputAtom<T>) & { remove: (id: string) => void };

interface Base {
  family: InputFamily<unknown>;
  storageKey: (id: string) => string;
}

/** Filled by `activeInputFamily` as each module's atoms are defined. */
const bases = new Map<CarriedKind, Base>();

function baseOf(kind: CarriedKind): Base {
  const base = bases.get(kind);
  if (!base) throw new Error(`no input atoms for ${kind}`);
  return base;
}

export function isStored(key: string): boolean {
  try {
    return localStorage.getItem(key) !== null;
  } catch {
    // Blocked site data: nothing is stored, so nothing was configured.
    return false;
  }
}

/** Analyses of the project as a whole, by kind. */
const projectStorage = createJSONStorage<Record<string, AnalysisEntry[]>>(() => localStorage);
export const projectAnalysesAtom = atomWithStorage<Record<string, AnalysisEntry[]>>(
  "elamx.projectAnalyses",
  {},
  projectStorage,
  { getOnInit: true },
);

export const listedKind = (kind: string): ListedKind | undefined => LISTED_KINDS.find((k) => k.id === kind);
const isCarried = (kind: string): kind is CarriedKind => kind in CARRIED;

/** Whether a laminate or the project can have analyses of this kind. */
export function isAnalysisKind(kind: string): boolean {
  return isCarried(kind) || Boolean(listedKind(kind)?.defaultInput);
}

// --- reading and writing the lists ------------------------------------------

/** `ownerId` is the laminate's id, or "" for a kind of the project. */
function readEntries(get: Getter, kind: string, ownerId: string): AnalysisEntry[] {
  if (isCarried(kind)) {
    const { family, storageKey } = baseOf(kind);
    // Read whether or not it is stored: storage cannot be subscribed to, and
    // every way an input appears or goes also changes its atom.
    const input = get(family(ownerId));
    const carry = get(laminateConfigFamily(ownerId)).carryOver ?? {};
    const extras = (carry[CARRIED[kind].extras] ?? []) as AnalysisEntry[];
    if (!isStored(storageKey(ownerId))) return extras;
    const unknown = carry[CARRIED[kind].unknown];
    return [{ name: carry[CARRIED[kind].name] ?? "", input, ...(unknown ? { unknown } : {}) }, ...extras];
  }
  const lists = listedKind(kind)?.scope === "project" ? get(projectAnalysesAtom) : get(laminateConfigFamily(ownerId)).analyses;
  return lists?.[kind] ?? [];
}

function writeEntries(get: Getter, set: Setter, kind: string, ownerId: string, entries: AnalysisEntry[]) {
  if (isCarried(kind)) {
    const { family, storageKey } = baseOf(kind);
    const [first, ...extras] = entries;
    const { name, unknown, extras: extrasKey } = CARRIED[kind];
    set(laminateConfigFamily(ownerId), (c: LaminateConfig) => {
      const carryOver: CarryOver = { ...c.carryOver, [extrasKey]: extras };
      if (first?.name) carryOver[name] = first.name;
      else delete carryOver[name];
      if (first?.unknown) carryOver[unknown] = first.unknown;
      else delete carryOver[unknown];
      return { ...c, carryOver };
    });
    if (!first) set(family(ownerId), RESET);
    else if (!isStored(storageKey(ownerId)) || get(family(ownerId)) !== first.input) set(family(ownerId), first.input);
    return;
  }
  const next = (lists: Record<string, AnalysisEntry[]> | undefined) => ({ ...lists, [kind]: entries });
  if (listedKind(kind)?.scope === "project") set(projectAnalysesAtom, (lists) => next(lists));
  else set(laminateConfigFamily(ownerId), (c: LaminateConfig) => ({ ...c, analyses: next(c.analyses) }));
}

// --- which one is open -------------------------------------------------------

const analysisKey = (kind: string, ownerId: string) => `${kind}|${ownerId}`;

/** View state, like the selected load case: neither saved nor undone. */
const selectedFamily = atomFamily((_key: string) => atom(0));

/** The analyses of one kind, in file order. */
export const analysesFamily = atomFamily((key: string) => {
  const at = key.indexOf("|");
  return atom((get) => readEntries(get, key.slice(0, at), key.slice(at + 1)));
});
export const analysesOf = (kind: string, ownerId = "") => analysesFamily(analysisKey(kind, ownerId));

/** The open one's position, 0 when the chosen one is gone. */
const activeIndexFamily = atomFamily((key: string) =>
  atom((get) => {
    const selected = get(selectedFamily(key));
    return selected < get(analysesFamily(key)).length ? selected : 0;
  }),
);
export const activeAnalysisIndex = (kind: string, ownerId = "") => activeIndexFamily(analysisKey(kind, ownerId));

export interface AnalysisRef {
  kind: ModuleType;
  /** Omitted for a kind of the project. */
  ownerId?: string;
  index: number;
}

export const selectAnalysisAtom = atom(null, (_get, set, { kind, ownerId = "", index }: AnalysisRef) => {
  set(selectedFamily(analysisKey(kind, ownerId)), index);
});

// --- the atom a page works on -------------------------------------------------

/**
 * The input of the open analysis, for one of the older kinds: `base` keeps
 * the first, under the storage key it always had.
 */
export function activeInputFamily<T>(
  kind: CarriedKind,
  base: InputFamily<T>,
  storageKey: (id: string) => string,
): InputFamily<T> {
  bases.set(kind, { family: base as unknown as InputFamily<unknown>, storageKey });
  const family = atomFamily((id: string): InputAtom<T> =>
    atom(
      (get) => {
        const first = get(base(id));
        const index = get(activeAnalysisIndex(kind, id));
        if (index === 0 && isStored(storageKey(id))) return first;
        return (readEntries(get, kind, id)[index]?.input as T) ?? (defaultInputOf(get, kind, id) as T);
      },
      (get, set, update) => {
        const index = get(activeAnalysisIndex(kind, id));
        const entries = readEntries(get, kind, id);
        if (index === 0 && (entries.length === 0 || isStored(storageKey(id)))) {
          // Not stored yet: the first edit changes what the page shows.
          const before = entries.length === 0 ? (defaultInputOf(get, kind, id) as T) : get(base(id));
          set(base(id), typeof update === "function" ? (update as (previous: T) => T | typeof RESET)(before) : update);
          return;
        }
        replaceInput(get, set, kind, id, index, update);
      },
    ),
  );
  return Object.assign((id: string) => family(id), {
    remove: (id: string) => {
      family.remove(id);
      base.remove(id);
      for (const each of [selectedFamily, activeIndexFamily, analysesFamily]) each.remove(analysisKey(kind, id));
    },
  });
}

/**
 * The input of the open analysis, for a kind declared in ./analyses. Without
 * an analysis it answers with the default, and the first edit creates one.
 */
export function listedInputFamily<T>(kind: ListedKind<T>): InputFamily<T> {
  return atomFamily((ownerId: string): InputAtom<T> => {
    let fallback: T | null = null;
    const initial = (get: Getter) => {
      if (!kind.defaultInput) throw new Error(`${kind.id} has no default input`);
      return (fallback ??= kind.defaultInput(get));
    };
    return atom(
      (get) => (get(analysesOf(kind.id, ownerId))[get(activeAnalysisIndex(kind.id, ownerId))]?.input as T) ?? initial(get),
      (get, set, update) => {
        if (get(analysesOf(kind.id, ownerId)).length === 0) {
          if (update === RESET) return;
          writeEntries(get, set, kind.id, ownerId, [{ name: "", input: initial(get) }]);
        }
        replaceInput(get, set, kind.id, ownerId, get(activeAnalysisIndex(kind.id, ownerId)), update);
      },
    );
  });
}

function replaceInput<T>(
  get: Getter,
  set: Setter,
  kind: string,
  ownerId: string,
  index: number,
  update: T | typeof RESET | ((previous: T) => T | typeof RESET),
) {
  const entries = readEntries(get, kind, ownerId);
  const next = typeof update === "function" ? (update as (previous: T) => T | typeof RESET)(entries[index].input as T) : update;
  writeEntries(
    get,
    set,
    kind,
    ownerId,
    next === RESET ? entries.filter((_, i) => i !== index) : entries.map((e, i) => (i === index ? { ...e, input: next } : e)),
  );
}

// --- what the tree does --------------------------------------------------------

/** "Plattenbeulen", then "Plattenbeulen 2" - the first number not taken. */
function freeName(label: string, taken: readonly string[]): string {
  if (!taken.includes(label)) return label;
  let nr = 2;
  while (taken.includes(`${label} ${nr}`)) nr++;
  return `${label} ${nr}`;
}

/** Adds an analysis - a copy of `from`, or the module's default - and opens
 *  it. `label` is what the module is called in the user's language. */
export const addAnalysisAtom = atom(
  null,
  (get, set, { kind, ownerId = "", label, from }: { kind: ModuleType; ownerId?: string; label: string; from?: number }) => {
    const entries = readEntries(get, kind, ownerId);
    const source = from === undefined ? undefined : entries[from];
    const input = source ? structuredClone(source.input) : defaultInputOf(get, kind, ownerId);
    const base = source?.name || label;
    // The only one needs no name: the module's stands in, in any language.
    const name = entries.length === 0 ? "" : freeName(base, entries.map((e) => e.name || label));
    writeEntries(get, set, kind, ownerId, [...entries, { name, input }]);
    set(selectAnalysisAtom, { kind, ownerId, index: entries.length });
  },
);

export const removeAnalysisAtom = atom(null, (get, set, { kind, ownerId = "", index }: AnalysisRef) => {
  const active = get(activeAnalysisIndex(kind, ownerId));
  writeEntries(get, set, kind, ownerId, readEntries(get, kind, ownerId).filter((_, i) => i !== index));
  // The open one stays open, one place further up if need be.
  set(selectAnalysisAtom, { kind, ownerId, index: active > index ? active - 1 : active === index ? 0 : active });
});

export const renameAnalysisAtom = atom(null, (get, set, { kind, ownerId = "", index, name }: AnalysisRef & { name: string }) => {
  writeEntries(get, set, kind, ownerId, readEntries(get, kind, ownerId).map((e, i) => (i === index ? { ...e, name } : e)));
});

type DefaultInput = (get: Getter, laminateId: string) => unknown;
const carriedDefaults = new Map<CarriedKind, DefaultInput>();
/** Declares what a new analysis of an older kind starts from. */
export function setDefaultInput(kind: CarriedKind, defaultInput: DefaultInput) {
  carriedDefaults.set(kind, defaultInput);
}

function defaultInputOf(get: Getter, kind: string, ownerId: string): unknown {
  const make = isCarried(kind) ? carriedDefaults.get(kind) : listedKind(kind)?.defaultInput;
  if (!make) throw new Error(`${kind} has no default input`);
  return make(get, ownerId);
}
