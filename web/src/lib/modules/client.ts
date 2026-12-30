// The client side of the modules' workers (workers/modules.worker.ts).
//
// As with the batch worker (lib/batchClient.ts): nothing is loaded before the
// first call, an idle worker is ended, and to cancel is to end the worker where
// it stands. As with the interactive one (lib/wasm.ts): a call can name a slot,
// and a newer call for the slot takes the place of one still waiting, whose
// caller gets the newer answer. So a net follows a drag as fast as it can be
// calculated and never falls behind.

import { createEvaluator, toModuleError, type Evaluate } from "./evaluate";
import { ModuleError, type ModuleCalls, type ModuleFn, type ModuleRequest, type ModuleResponse } from "./protocol";

/** Rejection reason of a cancelled call - to tell a cancel from a failure. */
export class ModuleCancelled extends Error {
  constructor() {
    super("cancelled");
    this.name = "ModuleCancelled";
  }
}

export interface ModuleCallOptions {
  /** What this call works out; a newer call for it replaces a waiting one. */
  slot?: string;
  /** 0 to 1. Only a sandwich reports any. */
  onProgress?: (done: number) => void;
}

export interface ModuleHandle<T> {
  promise: Promise<T>;
  /** Rejects the promise with `ModuleCancelled` at once. */
  cancel(): void;
}

/** The part of a Worker the client uses - what a test fakes. */
export interface ModuleWorker {
  postMessage(message: ModuleRequest): void;
  terminate(): void;
  onmessage: ((event: MessageEvent<ModuleResponse>) => void) | null;
  onerror: ((event: Event) => void) | null;
}

export interface ModulesClientOptions {
  /** Makes a worker, or returns null when there can be none. */
  createWorker?: () => ModuleWorker | null;
  /** Milliseconds without a call before the worker is ended. */
  idleMs?: number;
}

interface Caller {
  resolve: (value: unknown) => void;
  reject: (error: unknown) => void;
  onProgress?: (done: number) => void;
}

interface Entry {
  id: number;
  fn: ModuleFn;
  args: unknown[];
  slot?: string;
  callers: Caller[];
}

function defaultWorker(): ModuleWorker | null {
  if (typeof Worker === "undefined") return null;
  try {
    return new Worker(new URL("../../workers/modules.worker.ts", import.meta.url), {
      type: "module",
    }) as unknown as ModuleWorker;
  } catch {
    return null;
  }
}

let inThread: Promise<Evaluate> | null = null;

/** The module in this thread, for tests. */
function evaluatorInThread(): Promise<Evaluate> {
  inThread ??= import("../../modules-pkg/elamx_modules_wasm.js").then(async (core) => {
    // Node cannot fetch the file beside the script, see lib/wasm.ts
    const node = "process" in globalThis;
    await core.default(node ? { module_or_path: await readModule() } : undefined);
    return createEvaluator(core);
  });
  return inThread;
}

async function readModule(): Promise<Uint8Array> {
  const fsModule = "node:fs/promises";
  const urlModule = "node:url";
  const { readFile } = (await import(/* @vite-ignore */ fsModule)) as { readFile: (path: string) => Promise<Uint8Array> };
  const { fileURLToPath } = (await import(/* @vite-ignore */ urlModule)) as { fileURLToPath: (url: URL) => string };
  return readFile(fileURLToPath(new URL("../../modules-pkg/elamx_modules_wasm_bg.wasm", import.meta.url)));
}

export class ModulesClient {
  private readonly createWorker: () => ModuleWorker | null;
  private readonly idleMs: number;
  private worker: ModuleWorker | null = null;
  private running: Entry | null = null;
  private readonly queue: Entry[] = [];
  private nextId = 1;
  private idleTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(options: ModulesClientOptions = {}) {
    this.createWorker = options.createWorker ?? defaultWorker;
    this.idleMs = options.idleMs ?? 60_000;
  }

  /** Whether a worker is alive right now. */
  get alive(): boolean {
    return this.worker !== null;
  }

  /** The answer to a call, where nobody wants to cancel. */
  call<F extends ModuleFn>(fn: F, args: ModuleCalls[F]["args"], options?: ModuleCallOptions): Promise<ModuleCalls[F]["result"]> {
    return this.run(fn, args, options).promise;
  }

  run<F extends ModuleFn>(
    fn: F,
    args: ModuleCalls[F]["args"],
    { slot, onProgress }: ModuleCallOptions = {},
  ): ModuleHandle<ModuleCalls[F]["result"]> {
    let caller!: Caller;
    const promise = new Promise<unknown>((resolve, reject) => {
      caller = { resolve, reject, onProgress };
    });
    const waiting = slot === undefined ? undefined : this.queue.find((e) => e.fn === fn && e.slot === slot);
    if (waiting) {
      waiting.args = args;
      waiting.callers.push(caller);
    } else {
      this.queue.push({ id: this.nextId++, fn, args, slot, callers: [caller] });
    }
    this.pump();
    return { promise: promise as Promise<ModuleCalls[F]["result"]>, cancel: () => this.cancel(caller) };
  }

  private cancel(caller: Caller) {
    const entry = [this.running, ...this.queue].find((e) => e?.callers.includes(caller));
    if (!entry) return;
    entry.callers = entry.callers.filter((c) => c !== caller);
    caller.reject(new ModuleCancelled());
    // Somebody else still waits for this answer
    if (entry.callers.length > 0) return;
    if (entry === this.running) {
      this.end();
      this.running = null;
    } else {
      this.queue.splice(this.queue.indexOf(entry), 1);
    }
    this.pump();
  }

  private end() {
    this.worker?.terminate();
    this.worker = null;
  }

  private settle(entry: Entry, act: (caller: Caller) => void) {
    if (this.running !== entry) return;
    this.running = null;
    entry.callers.forEach(act);
    this.pump();
  }

  private pump() {
    if (this.running !== null) return;
    if (this.idleTimer !== null) clearTimeout(this.idleTimer);
    this.idleTimer = null;
    const next = this.queue.shift();
    if (!next) {
      if (this.worker !== null) this.idleTimer = setTimeout(() => this.end(), this.idleMs);
      return;
    }
    this.running = next;
    if (this.worker === null) {
      this.worker = this.createWorker();
      if (this.worker !== null) this.attach(this.worker);
    }
    if (this.worker === null) void this.runInThread(next);
    else this.worker.postMessage({ id: next.id, fn: next.fn, args: next.args });
  }

  private attach(worker: ModuleWorker) {
    worker.onmessage = ({ data }) => {
      const entry = this.running;
      // From a worker since ended, or about a call that was cancelled
      if (worker !== this.worker || !entry || data.id !== entry.id) return;
      if (data.type === "progress") {
        for (const caller of entry.callers) caller.onProgress?.(data.done);
      } else if (data.type === "done") {
        this.settle(entry, (caller) => caller.resolve(data.value));
      } else {
        // After an internal failure, or without memory, the next call gets a
        // fresh module
        if (data.error === null || data.error.code === "memory") this.end();
        this.settle(entry, (caller) => caller.reject(new ModuleError(data.error, data.message)));
      }
    };
    // The script did not load, or the browser ended the worker
    worker.onerror = () => {
      if (worker !== this.worker) return;
      this.end();
      const entry = this.running;
      if (entry) this.settle(entry, (caller) => caller.reject(new ModuleError(null, "the calculation stopped")));
    };
  }

  private async runInThread(entry: Entry) {
    try {
      const evaluate = await evaluatorInThread();
      if (this.running !== entry) return;
      const value = evaluate(entry.fn, entry.args, (done) => {
        for (const caller of entry.callers) caller.onProgress?.(done);
      });
      this.settle(entry, (caller) => caller.resolve(value));
    } catch (error) {
      this.settle(entry, (caller) => caller.reject(toModuleError(error)));
    }
  }
}

/** Two of them, so that a sandwich being calculated holds up no draping. */
export const drapingClient = new ModulesClient();
export const sandwichClient = new ModulesClient();
