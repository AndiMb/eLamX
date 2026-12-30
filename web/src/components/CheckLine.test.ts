// @vitest-environment jsdom
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";

it("has its box before the text among fields too, whichever stylesheet comes first", () => {
  const sheets = ["src/App.css", "src/components/CheckLine.css"].map((file) => readFileSync(file, "utf8"));
  document.body.innerHTML = '<div class="field-grid"><div class="check-line"><label><input type="checkbox">ΔT</label></div></div>';
  for (const order of [sheets, [...sheets].reverse()]) {
    document.head.innerHTML = order.map((css) => `<style>${css}</style>`).join("");
    expect(getComputedStyle(document.querySelector("label")!).flexDirection).toBe("row");
    expect(getComputedStyle(document.querySelector(".check-line")!).maxWidth).toBe("none");
    expect(getComputedStyle(document.querySelector("input")!).width).toBe("auto");
  }
});
