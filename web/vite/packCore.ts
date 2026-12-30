// Makes the calculation core's download small on any server - see
// src/lib/core/unpack.ts for the reason and the reader.
//
// Layout, all numbers as LEB128, gzip over everything:
//   size of the core, offset of the literal bytes,
//   then per step: count of literals, length of a repetition (0: none) and,
//   if there is one, where in the output it was before;
//   then the literal bytes.
import { gzipSync } from "node:zlib";

/** Shorter repetitions are left to gzip, which writes them more briefly. */
const MIN_MATCH = 16;
/** Within gzip's own reach a reference has to be worth more. */
const GZIP_REACH = 32 * 1024;
const MIN_NEAR_MATCH = 256;
/** How many earlier places with the same first bytes are looked at. */
const MAX_TRIES = 64;
const HASH_BITS = 20;

function writeNumber(out: number[], value: number) {
  while (value > 127) {
    out.push((value % 128) | 128);
    value = Math.floor(value / 128);
  }
  out.push(value);
}

export function packCore(core: Buffer): Buffer {
  const newest = new Int32Array(1 << HASH_BITS).fill(-1);
  const older = new Int32Array(core.length).fill(-1);
  const steps: number[] = [];
  const literals: Buffer[] = [];
  const last = core.length - 12;
  const hash = (i: number) => {
    const mixed =
      Math.imul(core.readInt32LE(i), 0x9e3779b1) ^
      Math.imul(core.readInt32LE(i + 4), 0x85ebca77) ^
      Math.imul(core.readInt32LE(i + 8), 0xc2b2ae3d);
    return (mixed ^ (mixed >>> 15)) & ((1 << HASH_BITS) - 1);
  };

  let start = 0; // of the literals not yet written
  let at = 0;
  while (at <= last) {
    let best = 0;
    let from = 0;
    let candidate = newest[hash(at)];
    for (let tries = 0; candidate >= 0 && tries < MAX_TRIES; tries++, candidate = older[candidate]) {
      let length = 0;
      while (at + length < core.length && candidate + length < at && core[candidate + length] === core[at + length]) length++;
      const needed = at - candidate < GZIP_REACH ? MIN_NEAR_MATCH : MIN_MATCH;
      if (length >= needed && length > best) {
        best = length;
        from = candidate;
      }
    }
    if (best) {
      writeNumber(steps, at - start);
      literals.push(core.subarray(start, at));
      writeNumber(steps, best);
      writeNumber(steps, from);
      start = at + best;
    }
    const next = at + (best || 1);
    for (; at < next && at <= last; at++) {
      const h = hash(at);
      older[at] = newest[h];
      newest[h] = at;
    }
    at = next;
  }
  if (start < core.length) {
    writeNumber(steps, core.length - start);
    literals.push(core.subarray(start));
    writeNumber(steps, 0);
  }

  const head: number[] = [];
  writeNumber(head, core.length);
  // The offset counts its own digits, so it is grown until it fits.
  for (let digits = 1; ; digits++) {
    const offset: number[] = [];
    writeNumber(offset, head.length + digits + steps.length);
    if (offset.length === digits) {
      head.push(...offset);
      break;
    }
  }
  return gzipSync(Buffer.concat([Buffer.from(head), Buffer.from(steps), ...literals]), { level: 9, memLevel: 9 });
}
