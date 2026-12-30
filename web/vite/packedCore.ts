import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";
import { packCore } from "./packCore.ts";

const WASM = fileURLToPath(new URL("../src/wasm-pkg/elamx_wasm_bg.wasm", import.meta.url));
const CACHE = fileURLToPath(new URL("../node_modules/.cache/elamx/", import.meta.url));

/**
 * Ships the calculation core packed.
 *
 * The app asks `lib/core/coreUrl.ts` where the core is; in a build that is the
 * packed file. It is called `.bin`, which every server knows how to send -
 * some answer an extension they have never heard of with "not found".
 */
export function packedCore(): Plugin {
  return {
    name: "elamx-packed-core",
    apply: "build",
    enforce: "pre",
    load(id) {
      if (!/[\\/]core[\\/]coreUrl\.ts$/.test(id)) return null;
      this.addWatchFile(WASM);
      const packed = packCore(readFileSync(WASM));
      mkdirSync(CACHE, { recursive: true });
      const file = `${CACHE}core-${createHash("sha256").update(packed).digest("hex").slice(0, 16)}.bin`;
      writeFileSync(file, packed);
      return `export { default as coreUrl } from ${JSON.stringify(`${file.replaceAll("\\", "/")}?url`)};`;
    },
    transform(code, id) {
      if (!/[\\/]elamx_wasm\.js$/.test(id)) return null;
      // What wasm-bindgen would fetch when it is not handed the module. It
      // always is, and the reference alone would ship the core a second time.
      const beside = /new URL\('elamx_wasm_bg\.wasm', import\.meta\.url\)/;
      if (!beside.test(code)) this.error("wasm-bindgen's glue no longer names the core as expected");
      return { code: code.replace(beside, "undefined"), map: null };
    },
  };
}
