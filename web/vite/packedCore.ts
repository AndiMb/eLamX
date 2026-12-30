import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";
import { packCore } from "./packCore.ts";

const CORES = [
  { name: "coreUrl", file: "core-full", wasm: "wasm-pkg/elamx_wasm_bg.wasm" },
  { name: "startCoreUrl", file: "core-start", wasm: "wasm-pkg/start/elamx_wasm_bg.wasm" },
  { name: "modulesUrl", file: "core-modules", wasm: "modules-pkg/elamx_modules_wasm_bg.wasm" },
].map((core) => ({ ...core, wasm: fileURLToPath(new URL(`../src/${core.wasm}`, import.meta.url)) }));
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
      mkdirSync(CACHE, { recursive: true });
      return CORES.map((core) => {
        this.addWatchFile(core.wasm);
        const packed = packCore(readFileSync(core.wasm));
        const file = `${CACHE}${core.file}-${createHash("sha256").update(packed).digest("hex").slice(0, 16)}.bin`;
        writeFileSync(file, packed);
        return `export { default as ${core.name} } from ${JSON.stringify(`${file.replaceAll("\\", "/")}?url`)};`;
      }).join("\n");
    },
    transform(code, id) {
      if (!/[\\/]elamx_(modules_)?wasm\.js$/.test(id)) return null;
      // What wasm-bindgen would fetch when it is not handed the module. It
      // always is, and the reference alone would ship the core a second time.
      const beside = /new URL\('elamx_(modules_)?wasm_bg\.wasm', import\.meta\.url\)/;
      if (!beside.test(code)) this.error("wasm-bindgen's glue no longer names the core as expected");
      return { code: code.replace(beside, "undefined"), map: null };
    },
  };
}
