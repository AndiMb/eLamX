import { coreUrl, modulesUrl, startCoreUrl } from "./coreUrl";
import { unpackCore } from "./unpack";

/** `start` can do no more than START_CALLS, and is a quarter of the size;
 *  `modules` is draping and sandwich panels. */
/** What the workers of the core itself load, as opposed to the modules'. */
export type MainPart = "start" | "full";
export type CorePart = MainPart | "modules";

const URLS: Record<CorePart, string> = { start: startCoreUrl, full: coreUrl, modules: modulesUrl };

/** What the core has that a start loads: the calculation the first page
 *  shows. Built without the feature `full`, see elamx-core/wasm/src/lib.rs. */
export const START_CALLS: readonly string[] = ["compute_clt"];

/** The file with the calculation core, as it comes from the server. */
export async function fetchCore(part: CorePart = "full"): Promise<ArrayBuffer> {
  const response = await fetch(URLS[part]);
  if (!response.ok) throw new Error(`the calculation core could not be loaded (${response.status} ${response.statusText})`);
  return response.arrayBuffer();
}

/** The WebAssembly module in such a file, packed or not. A server that knows
 *  gzip files may have taken the outer packing off already - then there is
 *  nothing here to recognise, and it is said rather than guessed at. */
export async function coreModule(file: ArrayBuffer): Promise<BufferSource> {
  const [a, b, c, d] = new Uint8Array(file, 0, Math.min(4, file.byteLength));
  if (a === 0x1f && b === 0x8b) return unpackCore(file);
  if (a === 0x00 && b === 0x61 && c === 0x73 && d === 0x6d) return file;
  throw new Error("the calculation core's file is damaged");
}
