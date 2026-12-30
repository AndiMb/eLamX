import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { packCore } from "../../../vite/packCore";
import { coreModule } from "./coreBinary";
import { unpackCore } from "./unpack";

const plain = (packed: Buffer) => new Uint8Array(packed);

/** Bytes without a pattern, but the same ones every time. */
function noise(length: number, seed = 1): Buffer {
  const out = Buffer.alloc(length);
  for (let i = 0; i < length; i++) {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
    out[i] = seed >>> 16;
  }
  return out;
}

describe("the packed calculation core", () => {
  it("is byte for byte the one it was made from", async () => {
    const core = readFileSync(new URL("../../wasm-pkg/elamx_wasm_bg.wasm", import.meta.url));
    const packed = packCore(core);
    expect(Buffer.from(await unpackCore(plain(packed))).equals(core)).toBe(true);
    expect(packed.length).toBeLessThan(gzipSync(core, { level: 9 }).length);
  });

  it.each([
    ["nothing", Buffer.alloc(0)],
    ["less than one repetition", noise(5)],
    ["no repetition", noise(3000)],
    ["one at the very end", Buffer.concat([noise(40_000), noise(40_000, 2), noise(40_000)])],
    ["one value throughout", Buffer.alloc(100_000, 7)],
  ])("survives with %s in it", async (_what, core) => {
    expect(Buffer.from(await unpackCore(plain(packCore(core)))).equals(core)).toBe(true);
  });

  it("is refused when it is damaged, never handed on in part", async () => {
    const packed = plain(packCore(Buffer.concat([noise(40_000), noise(40_000, 2), noise(40_000)])));
    await expect(unpackCore(packed.slice(0, -100))).rejects.toThrow();
    const flipped = packed.slice();
    flipped[flipped.length >> 1] ^= 1;
    await expect(unpackCore(flipped)).rejects.toThrow();
    await expect(unpackCore(plain(gzipSync(Buffer.from([10, 3, 200]))))).rejects.toThrow(/cut off/);
    await expect(unpackCore(plain(gzipSync(Buffer.from([10, 5, 0, 5, 3]))))).rejects.toThrow(/damaged/);
  });

  it("is told from the plain module, and from an error page", async () => {
    const core = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0]);
    expect(await coreModule(core.buffer)).toBe(core.buffer);
    expect(await coreModule(plain(packCore(Buffer.from(core))).slice().buffer)).toEqual(core);
    await expect(coreModule(new TextEncoder().encode("<!doctype html>").buffer)).rejects.toThrow(/damaged/);
  });
});
