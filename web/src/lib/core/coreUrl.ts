// Where the calculation core is. This is the file wasm-pack made, for the dev
// server; the build puts a packed one in its place (vite/packedCore.ts).
export { default as coreUrl } from "../../wasm-pkg/elamx_wasm_bg.wasm?url";
