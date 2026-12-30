import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { FailureSequenceChartView, type FailureSequenceChartViewProps } from "./FailureSequenceChart";

const draw = (factors: number[], lpf: number | null) =>
  renderToStaticMarkup(
    createElement(FailureSequenceChartView, {
      plies: [{ number: 1, angle: 0 }, { number: 2, angle: 90 }],
      events: factors.map((rf, step) => ({ step, layerNumber: step + 1, rf, type: "MatrixFailure", failureName: "", criterion: "puck" })),
      fpf: factors[0],
      lpf,
      locale: "de",
      labels: { aria: "", xAxis: "", ply: String, fpf: "FPF", lpf: "LPF", type: String, step: String, criterion: String, mode: String },
      width: 600,
    } as FailureSequenceChartViewProps),
  );

// A ply that no criterion sees a load in never fails: its factor is infinite.
it("draws the finite factors only", () => {
  const drawn = draw([1.2, Infinity], Infinity);
  expect(drawn).not.toMatch(/NaN|Infinity/);
  expect(drawn.match(/seq-mark/g)).toHaveLength(1);
  expect(drawn).toContain("FPF");
  expect(drawn).not.toContain("LPF");
  expect(draw([Infinity, NaN], Infinity)).toBe("");
});
