import { coreUrl } from "./coreUrl";
import { unpackCore } from "./unpack";

/** The file with the calculation core, as it comes from the server. */
export async function fetchCore(): Promise<ArrayBuffer> {
  const response = await fetch(coreUrl);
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
