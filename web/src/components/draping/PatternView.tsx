import { useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { useT } from "../../i18n";
import { ChartSnapshotButton } from "../charts/ChartSnapshotButton";
import { patternView, yarnLine } from "../../lib/draping/pattern";
import type { Draped } from "./useDraped";

/** The flat pattern, turned so that the warp runs in its own direction. */
export function PatternView({
  draped,
  colors,
  spot,
  onPick,
  onStart,
  name,
}: {
  draped: Draped;
  colors: Uint8Array;
  spot: readonly [number, number] | null;
  /** x and y of the pattern, mm. */
  onPick: (x: number, y: number) => void;
  onStart: (x: number, y: number) => void;
  name: string;
}) {
  const t = useT();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const { net, input } = draped;
  const view = useMemo(() => patternView(net.pattern, input.warp_angle, size.width, size.height), [net, input.warp_angle, size]);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const observer = new ResizeObserver(() => setSize({ width: element.clientWidth, height: element.clientHeight }));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context || !size.width) return;
    const ratio = window.devicePixelRatio || 1;
    element.width = Math.round(size.width * ratio);
    element.height = Math.round(size.height * ratio);
    context.scale(ratio, ratio);
    context.lineJoin = "round";
    const at = (points: Float32Array, i: number) => view.toScreen(points[2 * i], points[2 * i + 1]);

    // Edges in the colour of the cell, or the seams between them would shine through
    context.lineWidth = 0.6;
    for (let i = 0; i < net.cells.length; i += 3) {
      const color = `rgb(${colors[3 * i]} ${colors[3 * i + 1]} ${colors[3 * i + 2]})`;
      context.fillStyle = color;
      context.strokeStyle = color;
      context.beginPath();
      for (let k = i; k < i + 3; k++) context.lineTo(...at(net.pattern, k));
      context.closePath();
      context.fill();
      context.stroke();
    }

    const piece = (i: number) => {
      context.moveTo(...at(net.yarnPattern, 2 * i));
      context.lineTo(...at(net.yarnPattern, 2 * i + 1));
    };
    context.strokeStyle = "rgb(26 38 51 / 40%)";
    context.beginPath();
    net.yarnStart.forEach((start, i) => !start && piece(i));
    context.stroke();
    context.strokeStyle = "#0d0d0d";
    context.lineWidth = 1.8;
    for (const weft of [false, true]) {
      const line = yarnLine(net.yarnPattern, net.yarnStart, weft);
      if (!line) continue;
      context.setLineDash(weft ? [6, 4] : []);
      context.beginPath();
      for (const end of line) context.lineTo(...view.toScreen(...end));
      context.stroke();
    }
    context.setLineDash([]);

    const dot = ([x, y]: [number, number], radius: number, color: string) => {
      context.beginPath();
      context.arc(x, y, radius, 0, 2 * Math.PI);
      context.fillStyle = color;
      context.fill();
      context.lineWidth = 2;
      context.strokeStyle = "#fff";
      context.stroke();
    };
    dot(view.toScreen(0, 0), 4.5, "#0d0d0d");
    if (spot) dot(view.toScreen(...spot), 6, "#b0179b");
  }, [net, colors, view, spot, size]);

  const place = (event: MouseEvent<HTMLCanvasElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    return view.toPattern(event.clientX - box.left, event.clientY - box.top);
  };

  return (
    <div className="draping-picture">
      <canvas
        ref={canvas}
        className="draping-canvas pattern"
        role="img"
        aria-label={t("draping.view.pattern.aria")}
        onClick={(event) => onPick(...place(event))}
        onDoubleClick={(event) => onStart(...place(event))}
      />
      <span className="draping-picture-hint">{t("draping.view.pattern.hint")}</span>
      <div className="draping-picture-tools">
        <ChartSnapshotButton target={canvas} name={name} />
      </div>
    </div>
  );
}
