// Where the calculation core is, whole and with only what a start needs, and the
// module of draping and sandwich panels. These
// are the files wasm-pack made, for the dev server; the build puts packed ones
// in their place (vite/packedCore.ts).
export { default as coreUrl } from "../../wasm-pkg/elamx_wasm_bg.wasm?url";
export { default as modulesUrl } from "../../modules-pkg/elamx_modules_wasm_bg.wasm?url";
export { default as startCoreUrl } from "../../wasm-pkg/start/elamx_wasm_bg.wasm?url";
