import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { createElement } from "react";
import { XYChart } from "../components/details/XYChart";
import { checkKeys } from "./uniqueKeys";

describe("the keys of a list", () => {
  it("are checked in what the tests render", () => {
    const item = (key: string) => createElement("li", { key });
    expect(() => checkKeys([item("a"), item("b"), [item("a")]], "ul")).not.toThrow();
    expect(() => checkKeys([item("a"), item("b"), item("a")], "ul")).toThrow(/two children with the same key, "a", in <ul>/);
  });

  it("do not come from a label, which may be there twice", () => {
    const series = [0, 1].map((color) => ({ label: "A", color, points: [[0, 0], [1, 1]] as const }));
    const chart = createElement(XYChart, { title: "", name: "", xLabel: "", yLabel: "", series, data: () => ({ title: "", columns: [], rows: [] }) } as never);
    expect(() => renderToStaticMarkup(chart)).not.toThrow();
  });
});
