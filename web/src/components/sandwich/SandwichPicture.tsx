import { useMemo, useState } from "react";
import { deflectionOn, evenGrid, reservesOn } from "../../lib/sandwich/field";
import type { BoundaryConditionId } from "../../lib/types";
import { formatFixed, formatSignificant, formatSignificantBeside } from "../../lib/numberFormat";
import { peakOf } from "../../lib/plateScene/scale";
import type { SandwichResult } from "../../store/sandwichAtoms";
import { useLocale, useT } from "../../i18n";
import { PlateLegend, type PlateLegendModel } from "../charts/PlateLegend";
import { PlateView3D, type PlateViewLoad } from "../charts/PlateView3D";

type FieldId = "deflection" | "face_top" | "face_bottom" | "core" | `mode${number}`;

/** Where the reserve factors stand in the core's answer. */
const PARTS = { face_bottom: 0, core: 1, face_top: 2 } as const;
const MIDDLE = 1;
/** The colours of reserve factors reach from 0 to this. */
const RESERVE_END = 2;
const EDGES = { free: "F", simple: "S", clamped: "C" } as const;

/** The panel in space, with the result chosen on it. */
export function SandwichPicture({ result }: { result: SandwichResult }) {
  const t = useT();
  const locale = useLocale();
  const [chosen, setField] = useState<FieldId>("deflection");
  const [factor, setFactor] = useState(0.12);
  const [layers, setLayers] = useState({ supports: true, loads: true, stiffeners: false, reference: true });
  const { data } = result;
  const { input } = result.request;
  const { eigenvalues, thickness } = data.summary;
  // Another result may have fewer modes
  const field: FieldId = chosen.startsWith("mode") && Number(chosen.slice(4)) >= eigenvalues.length ? "deflection" : chosen;
  const mode = field.startsWith("mode") ? Number(field.slice(4)) : null;
  const reserve = field === "face_top" || field === "face_bottom" || field === "core";

  // Load factors and reserve factors are read against 1.
  const number = (v: number) => formatSignificant(v, 4, locale);
  const againstOne = (v: number) => formatSignificantBeside(v, 1, 4, locale);
  const nameOf = (id: FieldId) =>
    id.startsWith("mode")
      ? t("sandwich.field.mode", { number: Number(id.slice(4)) + 1, factor: againstOne(eigenvalues[Number(id.slice(4))]) })
      : t(`sandwich.field.${id as Exclude<FieldId, `mode${number}`>}`);
  const name = nameOf(field);

  const grid = useMemo(() => evenGrid(data), [data]);
  const shape = useMemo(
    () => deflectionOn(data, mode === null ? data.displacement[MIDDLE] : data.modes[mode][MIDDLE], grid),
    [data, grid, mode],
  );
  const reserves = useMemo(
    () => (reserve ? reservesOn(data, data.fields[PARTS[field as keyof typeof PARTS]], grid) : null),
    [data, grid, field, reserve],
  );

  const legend = useMemo((): PlateLegendModel => {
    if (reserves) {
      const all = reserves.flat().filter((v) => v !== null);
      const text = (v: number) => (v >= 1e6 ? "∞" : formatSignificantBeside(v, 1, 4, locale));
      return {
        title: name,
        unit: null,
        ticks: [
          { t: 0, text: "0" },
          { t: 0.5, text: "1" },
          { t: 1, text: t("sandwich.legend.above") },
        ],
        anchor: 0.5,
        range: all.length > 0 ? t("sandwich.legend.range", { minimum: text(Math.min(...all)), maximum: text(Math.max(...all)) }) : "–",
        kind: "reserve",
        gaps: reserves.flat().length - all.length,
      };
    }
    const peak = peakOf(shape) || 1;
    const all = shape.flat();
    const text = (v: number) => formatSignificant(v, 3, locale);
    return {
      title: name,
      unit: mode === null ? "mm" : null,
      ticks: [
        { t: 0, text: text(-peak) },
        { t: 0.5, text: "0" },
        { t: 1, text: `+${text(peak)}` },
      ],
      anchor: 0.5,
      range:
        mode === null
          ? t("sandwich.legend.range", { minimum: text(Math.min(...all)), maximum: text(Math.max(...all)) })
          : t("sandwich.mode.unit"),
      kind: "diverging",
      gaps: 0,
    };
  }, [reserves, shape, mode, name, locale, t]);

  const load = useMemo((): PlateViewLoad => {
    if (input.structure === "bending") {
      const [each, places] = input.load_span > 0 ? [input.force / 2, [-input.load_span / 2, input.load_span / 2]] : [input.force, [0]];
      // The force counts downwards, the picture's upwards
      return { kind: "lines", loads: places.map((x) => ({ name: "F", x, force: -each })) };
    }
    // The deflection belongs to the loads across the plate, a mode to those in it
    return mode === null && input.pressure !== 0
      ? ({ kind: "transverse", loads: [{ name: "p", kind: "Surface", force: input.pressure }] })
      : { kind: "inPlane", nx: input.nx, ny: input.ny, nxy: input.nxy };
  }, [input, mode]);

  const total = thickness[0] + thickness[1] + thickness[2];
  const boundaries = useMemo(() => {
    const lower = thickness[0] / total - 0.5;
    return [-0.5, lower, lower + thickness[1] / total, 0.5];
  }, [thickness, total]);
  const [x, y] = [grid.x[grid.x.length - 1], grid.y[grid.y.length - 1]];
  const supports = input.structure === "plate" ? input.edges.map((e) => EDGES[e]) : null;
  const lineSupports = useMemo(
    () => (input.structure === "bending" ? [-input.support_span / 2, input.support_span / 2] : undefined),
    [input],
  );
  const pair = (i: number) => (supports ? (`${supports[i]}${supports[i + 1]}` as BoundaryConditionId) : undefined);

  const options: FieldId[] = ["deflection", "face_top", "face_bottom", "core", ...eigenvalues.map((_, i) => `mode${i}` as const)];
  return (
    <div className="chart viz sandwich-picture">
      <div className="chart-controls sandwich-controls">
        <label>
          <span className="field-label">{t("sandwich.field")}</span>
          <select value={field} onChange={(e) => setField(e.target.value as FieldId)}>
            {options.map((id) => (
              <option key={id} value={id}>
                {nameOf(id)}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span className="field-label">{t("sandwich.factor")}</span>
          <input type="range" min={0} max={0.4} step={0.01} value={factor} onChange={(e) => setFactor(Number(e.target.value))} />
        </label>
      </div>
      <div className="plate3d-with-legend">
        <PlateView3D
          surface={shape}
          values={reserves ?? shape}
          length={x}
          width={y}
          thickness={total}
          plyBoundaries={boundaries}
          deflectionFraction={factor}
          scale={reserve ? "reserve" : "diverging"}
          bounds={reserve ? [0, RESERVE_END] : undefined}
          bcX={pair(0)}
          bcY={pair(2)}
          lineSupports={lineSupports}
          load={load}
          layers={layers}
          onToggleLayer={(layer) => setLayers((v) => ({ ...v, [layer]: !v[layer] }))}
          readoutText={({ x: px, y: py, value }) =>
            t("sandwich.readout", {
              value: value === null ? "–" : value >= 1e6 ? "∞" : `${(reserve ? againstOne : number)(value)}${legend.unit ? ` ${legend.unit}` : ""}`,
              // The core counts from the middle of the plate
              x: formatFixed(px - x / 2, 0, locale),
              y: formatFixed(py - y / 2, 0, locale),
            })
          }
          legend={legend}
          exportName={`${t("sandwich.label")}-${name}`}
          ariaLabel={t("sandwich.view.aria", { field: name })}
        />
        <PlateLegend model={legend} />
      </div>
    </div>
  );
}
