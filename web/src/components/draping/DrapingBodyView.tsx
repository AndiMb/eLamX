import { useEffect, useRef, useState, type Dispatch, type PointerEvent, type SetStateAction } from "react";
import { RotateCcw } from "lucide-react";
import { DEFAULT_ORBIT, ORBIT_GESTURES, type OrbitCamera } from "../../lib/gl/camera";
import { createDrapingScene, fitsFrame, frameOf, pickCell, type DrapingFrame, type DrapingMark, type DrapingScene } from "../../lib/draping/scene";
import { useOrbitControls } from "../../lib/useOrbitControls";
import { useT } from "../../i18n";
import { ChartSnapshotButton } from "../charts/ChartSnapshotButton";
import type { Draped } from "./useDraped";

/** Further than this and it was turning, not pointing. */
const TAP = 6;

/** The corner of the net at a place of the flat pattern, with its normal. */
function markAt({ net }: Draped, [x, y]: readonly [number, number]): DrapingMark {
  let best = 0;
  let nearest = Infinity;
  for (let i = 0; i < net.cells.length; i++) {
    const d = (net.pattern[2 * i] - x) ** 2 + (net.pattern[2 * i + 1] - y) ** 2;
    if (d < nearest) [nearest, best] = [d, i];
  }
  const triple = (a: Float32Array) => [a[3 * best], a[3 * best + 1], a[3 * best + 2]] as [number, number, number];
  return { at: triple(net.positions), normal: triple(net.normals) };
}

/** The draped body to turn and to point at. */
export function DrapingBodyView({
  draped,
  colors,
  spot,
  camera,
  setCamera,
  onPick,
  name,
}: {
  draped: Draped;
  colors: Uint8Array;
  /** Where the spot is in the flat pattern. */
  spot: readonly [number, number] | null;
  camera: OrbitCamera;
  setCamera: Dispatch<SetStateAction<OrbitCamera>>;
  onPick: (cell: number) => void;
  /** Of the saved picture. */
  name: string;
}) {
  const t = useT();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [scene, setScene] = useState<DrapingScene | null>(null);
  const [missing, setMissing] = useState(false);
  const [resized, setResized] = useState(0);
  const frame = useRef<{ body: string; value: DrapingFrame } | null>(null);
  const { body, net, input } = draped;

  // The scene lives as long as the canvas - and once more after the graphics
  // driver took it away, which phones do to pages in the background.
  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    let current: DrapingScene | null = null;
    const start = () => {
      current = createDrapingScene(element);
      setScene(current);
      setMissing(current === null);
    };
    const onLost = (event: Event) => {
      event.preventDefault();
      setScene(null);
    };
    start();
    element.addEventListener("webglcontextlost", onLost);
    element.addEventListener("webglcontextrestored", start);
    const observer = new ResizeObserver(() => setResized((n) => n + 1));
    observer.observe(element);
    return () => {
      observer.disconnect();
      element.removeEventListener("webglcontextlost", onLost);
      element.removeEventListener("webglcontextrestored", start);
      current?.dispose();
    };
  }, []);

  useEffect(() => scene?.setBody(body), [scene, body]);
  useEffect(() => scene?.setNet(net), [scene, net]);
  useEffect(() => scene?.setColors(colors), [scene, colors]);
  useEffect(() => {
    scene?.setMarks(markAt(draped, [0, 0]), spot && markAt(draped, spot));
  }, [scene, draped, spot]);
  useEffect(() => {
    // The frame stays while a dimension is dragged, or the body would seem to
    // stand still and its surroundings to move.
    if (!frame.current || frame.current.body !== input.body || !fitsFrame(frame.current.value, body.positions)) {
      frame.current = { body: input.body, value: frameOf(body.positions) };
    }
    const wanted = requestAnimationFrame(() => frame.current && scene?.render(camera, frame.current.value));
    return () => cancelAnimationFrame(wanted);
  }, [scene, camera, body, net, colors, spot, input.body, resized]);

  const orbit = useOrbitControls(canvas, camera, setCamera, ORBIT_GESTURES);
  const pressed = useRef<{ x: number; y: number } | null>(null);
  const tap = (event: PointerEvent<HTMLCanvasElement>) => {
    const from = pressed.current;
    pressed.current = null;
    if (!from || !frame.current || Math.hypot(event.clientX - from.x, event.clientY - from.y) > TAP) return;
    const box = event.currentTarget.getBoundingClientRect();
    const cell = pickCell(net, camera, frame.current.value, { x: event.clientX - box.left, y: event.clientY - box.top }, box);
    if (cell !== null) onPick(cell);
  };

  return (
    <div className="draping-picture">
      <canvas
        ref={canvas}
        className="draping-canvas body"
        role="img"
        aria-label={t("draping.view.body.aria")}
        {...orbit}
        onPointerDown={(event) => {
          // A second finger is zooming
          pressed.current = event.isPrimary ? { x: event.clientX, y: event.clientY } : null;
          orbit.onPointerDown(event);
        }}
        onPointerUp={(event) => {
          orbit.onPointerUp(event);
          tap(event);
        }}
      />
      {missing && <p className="hint draping-missing">{t("draping.noWebGl")}</p>}
      <div className="draping-picture-tools">
        <button type="button" className="icon-button" title={t("draping.view.reset")} aria-label={t("draping.view.reset")} onClick={() => setCamera(DEFAULT_ORBIT)}>
          <RotateCcw size={16} aria-hidden="true" />
        </button>
        <ChartSnapshotButton target={canvas} name={name} />
      </div>
    </div>
  );
}
