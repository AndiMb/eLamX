// Times every calculation in Node: node bench/node.mjs <package> [name part]
// The package is what `wasm-pack build --target web` wrote.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { cases, time } from "./cases.mjs";

const folder = resolve(process.argv[2]);
const core = await import(pathToFileURL(`${folder}/elamx_wasm.js`));
const bytes = readFileSync(`${folder}/elamx_wasm_bg.wasm`);
const start = performance.now();
await core.default({ module_or_path: bytes });
console.log(`${bytes.length} bytes, started in ${(performance.now() - start).toFixed(1)} ms`);
for (const item of cases.filter((c) => c.name.includes(process.argv[3] ?? ""))) {
  let line;
  try {
    const { first, ms, least, bytes } = time(core, item);
    line = `${ms.toFixed(2).padStart(10)} ms  least ${least.toFixed(2).padStart(9)} ms  first ${first.toFixed(1).padStart(8)} ms  ${String(bytes).padStart(8)} bytes`;
  } catch (error) {
    line = `failed: ${error}`;
  }
  console.log(`${item.name.padEnd(42)}${line}`);
}
