import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

// Node environment, not jsdom: what is worth testing here is arithmetic and
// state - stacking notation, number formatting, unit conversion, the store's
// migrations and the comparison's bookkeeping. None of it needs a DOM, and the
// pieces that do (canvas projection, pointer handling) are checked in a real
// browser instead, where a jsdom stub would prove nothing.
//
// `setup.ts` supplies the one browser API the store does need: localStorage,
// which every persisted atom reads at module load.
export default defineConfig({
  resolve: {
    alias: [
      // The package's `main` is a UMD build that expects `window.jsPDF`; the
      // app gets the ES build through `module`, and so do the tests.
      { find: "svg2pdf.js", replacement: "svg2pdf.js/dist/svg2pdf.es.min.js" },
      // The same key twice in a list is an error in the tests.
      { find: /^react\/jsx(-dev)?-runtime$/, replacement: fileURLToPath(new URL("./src/test/uniqueKeys.ts", import.meta.url)) },
    ],
  },
  test: {
    environment: "node",
    include: ["src/**/*.test.ts"],
    setupFiles: ["./src/test/setup.ts"],
    // The first test of a file loads its pages, which takes a small build
    // server longer than the usual five seconds.
    testTimeout: 30_000,
    hookTimeout: 30_000,
  },
});
