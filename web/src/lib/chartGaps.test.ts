import { describe, expect, it } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { gapPath } from "./chartPath";
import { withoutNoise } from "./numberFormat";
import { metricRange, sheetPlies, valueAt, valueRange } from "./throughThicknessSheet";
import { LIGHT_CHART_COLORS } from "./chartColors";
import { AbdHeatmapView } from "../components/charts/AbdHeatmap";
import { PolarChartView } from "../components/charts/AngleSweepChart";
import { CarpetPlotChart } from "../components/charts/CarpetPlotChart";
import { CutoutEdgeChart } from "../components/charts/CutoutEdgeChart";
import { StrainShapeView } from "../components/charts/StrainShapeView";
import type { AngleSweepResponse, CarpetPlotDto, CutoutPointDto, LayerResultDto } from "./types";

// `null` is what the core's JSON holds where a result is not a number; as a
// number it counts as 0. None of these pictures may show it as one.
const NONE = null as unknown as number;
const count = (html: string, part: RegExp) => (html.match(part) ?? []).length;

describe("a value that is not a number", () => {
  it("breaks a curve instead of pulling it to zero", () => {
    const values = [1, 2, null, 4];
    expect(gapPath(4, (i) => (values[i] === null ? null : [i, values[i]]))).toBe("M0.00,1.00 L1.00,2.00 M3.00,4.00");
  });

  it("is not rounded away as noise", () => {
    expect(withoutNoise(NONE, 100)).toBeNull();
  });

  it("is left out at the edge of a cutout", () => {
    const point = (alpha: number, n_theta: number) => ({ alpha, n_theta }) as unknown as CutoutPointDto;
    const html = renderToStaticMarkup(
      createElement(CutoutEdgeChart, {
        points: [point(0, 1), point(90, 3), point(180, NONE), point(270, 3), point(360, 1)],
        quantity: "n_theta",
        peakAlpha: 90,
      }),
    );
    expect(html).toMatch(/d="M[^L]*L[^M]*M[^L]*L[^"]*"/);
  });

  it("is left out of the polar diagram, which is absent without any number", () => {
    const sweep = (a11: number[]) => ({ angle_deg: [0, 90, 180, 270], a11 }) as unknown as AngleSweepResponse;
    const draw = (a11: number[]) =>
      renderToStaticMarkup(createElement(PolarChartView, { data: sweep(a11), keys: ["a11"], locale: "de", aria: "" }));
    expect(draw([1, 2, NONE, 2])).toMatch(/d="M[^M]*M[^Z"]*"/);
    expect(draw([1, 2, 1, 2])).toMatch(/d="M[^M]* Z"/);
    expect(draw([NONE, NONE, NONE, NONE])).toBe("");
  });

  it("is left out of the carpet plot, which says so without any number", () => {
    const plot = (values: number[]) =>
      ({
        value: "ex",
        curves: [{ fraction_0: 0, without_90: false, fraction_45: [0, 0.5, 1], values }],
      }) as unknown as CarpetPlotDto;
    const draw = (values: number[]) => renderToStaticMarkup(createElement(CarpetPlotChart, { plot: plot(values) }));
    // The axis starts near the smallest value and not at the missing one.
    const partial = draw([NONE, 100, 120]);
    expect(partial).toContain("98,8");
    expect(partial).not.toContain("NaN");
    expect(draw([NONE, NONE, NONE])).toContain("Nicht darstellbar");
  });

  it("gets no colour in the heatmap", () => {
    const abd = Array.from({ length: 6 }, () => [1, 1, 1, 1, 1, 1]);
    abd[0][0] = NONE;
    const html = renderToStaticMarkup(
      createElement(AbdHeatmapView, { abd, colors: LIGHT_CHART_COLORS, locale: "de", aria: "" }),
    );
    expect(count(html, /fill="none"/g)).toBe(1);
  });

  it("does not show as an undeformed square", () => {
    const strains = { epsilon_x: NONE, epsilon_y: NONE, gamma_xy: NONE, kappa_x: NONE, kappa_y: NONE, kappa_xy: NONE };
    const html = renderToStaticMarkup(createElement(StrainShapeView, { strains }));
    expect(html).toContain("Nicht darstellbar");
    expect(html).not.toContain("canvas");
  });

  it("neither widens the sheet's axis nor reads as zero under the pointer", () => {
    const state = (v: number) => ({ stress: [v, v, v], strain: [v, v, v] });
    const rf = { minimal_reserve_factor: NaN, failure_name: "", failure_type: "Undamaged" };
    const result = {
      layer_number: 1,
      sss_lower: state(NONE), sss_upper: state(NONE), sss_lower_global: state(NONE), sss_upper_global: state(NONE),
      rr_lower: rf, rr_upper: rf, governing_lower: "puck", governing_upper: "puck", failed: false, by_criterion: [],
    } as unknown as LayerResultDto;
    const plies = sheetPlies([{ layer_number: 1, angle_deg: 0, material_id: "m", zm: 0, thickness: 1 }], [result]);
    expect(valueAt(plies[0], "stress", "local", 0, 0)).toBeNaN();
    expect(valueRange(plies, "stress", "local", 0)).toEqual([-1, 1]);
    expect(metricRange(plies, "rf")).toEqual([0, 1.05]);
  });
});
