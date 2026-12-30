// A draped body in WebGL2: the body, the net on it in the core's colours, its
// yarns, and two marks. Drawn as eLamX does (NetShape.java): the net without any
// light, because a shadow would look like a larger shear angle.
import { viewOf, viewProjectionOf, FAR_PLANE, FIELD_OF_VIEW, NEAR_PLANE, type OrbitCamera } from "../gl/camera";
import { createGl, resizeToDisplay } from "../gl/context";
import { perspective } from "../gl/mat4";
import { createProgram } from "../gl/program";
import type { DrapedNetData, DrapingBodyData } from "../modules/protocol";

/** The body lies this part of its size below the net, or it would show through. */
const SINK = 0.006;
/** And the marks stand this much above it. */
const LIFT = 0.02;

const PLACE = `
uniform mat4 uView;
uniform mat4 uProjection;
uniform vec3 uCenter;
uniform float uScale;
vec4 place(vec3 p) {
  return uProjection * uView * vec4((p - uCenter) * uScale, 1.0);
}`;

const SURFACE_VERTEX = `#version 300 es
in vec3 aPosition;
in vec3 aNormal;
in vec3 aColor;
uniform float uSink;
out vec3 vNormal;
out vec3 vColor;
${PLACE}
void main() {
  vNormal = mat3(uView) * aNormal;
  vColor = aColor;
  gl_Position = place(aPosition - uSink * aNormal);
}`;

const SURFACE_FRAGMENT = `#version 300 es
precision highp float;
in vec3 vNormal;
in vec3 vColor;
/** Alpha 0: the colour of the corner, without light. */
uniform vec4 uColor;
out vec4 fragColor;
void main() {
  float light = 0.6 + 0.4 * abs(normalize(vNormal).z);
  fragColor = vec4(mix(vColor, uColor.rgb * light, uColor.a), 1.0);
}`;

const LINE_VERTEX = `#version 300 es
in vec3 aPosition;
uniform vec2 uShift;
uniform float uSize;
${PLACE}
void main() {
  gl_Position = place(aPosition);
  gl_Position.xy += uShift * gl_Position.w;
  gl_PointSize = uSize;
}`;

const LINE_FRAGMENT = `#version 300 es
precision highp float;
uniform vec4 uColor;
/** Radius of the coloured part of a point, 0 to 1; 0 for a line. */
uniform float uDot;
out vec4 fragColor;
void main() {
  fragColor = uColor;
  if (uDot > 0.0) {
    float r = length(gl_PointCoord - 0.5) * 2.0;
    if (r > 1.0) discard;
    if (r > uDot) fragColor = vec4(1.0);
  }
}`;

const BODY: Rgba = [0.72, 0.74, 0.76, 1];
const YARN: Rgba = [0.1, 0.15, 0.2, 0.45];
const START: Rgba = [0.05, 0.05, 0.05, 1];
/** A strong violet that no colour scale has. */
const SPOT: Rgba = [0.69, 0.09, 0.61, 1];

type Rgba = [number, number, number, number];
type Triple = [number, number, number];

/** What the picture is centred on and how large one mm is in it. */
export interface DrapingFrame {
  center: Triple;
  scale: number;
}

/** The frame that shows all of a body. */
export function frameOf(positions: Float32Array): DrapingFrame {
  const low = [Infinity, Infinity, Infinity];
  const high = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < positions.length; i++) {
    low[i % 3] = Math.min(low[i % 3], positions[i]);
    high[i % 3] = Math.max(high[i % 3], positions[i]);
  }
  const center = low.map((v, d) => (v + high[d]) / 2) as Triple;
  let radius = 0;
  for (let i = 0; i < positions.length; i += 3) {
    radius = Math.max(radius, Math.hypot(positions[i] - center[0], positions[i + 1] - center[1], positions[i + 2] - center[2]));
  }
  return { center, scale: 0.72 / Math.max(radius, 1e-6) };
}

/** Whether a body still fits its frame and does not get lost in it. */
export function fitsFrame(frame: DrapingFrame, positions: Float32Array): boolean {
  const own = frameOf(positions);
  const ratio = own.scale / frame.scale;
  return ratio > 0.8 && ratio < 1.8;
}

export interface DrapingMark {
  at: Triple;
  normal: Triple;
}

export interface DrapingScene {
  setBody(body: DrapingBodyData): void;
  setNet(net: Pick<DrapedNetData, "positions" | "normals" | "yarnPositions" | "yarnStart">): void;
  setColors(colors: Uint8Array): void;
  setMarks(start: DrapingMark | null, spot: DrapingMark | null): void;
  render(camera: OrbitCamera, frame: DrapingFrame): void;
  dispose(): void;
}

export function createDrapingScene(canvas: HTMLCanvasElement): DrapingScene | null {
  const gl = createGl(canvas);
  if (!gl) return null;
  const surface = createProgram(gl, SURFACE_VERTEX, SURFACE_FRAGMENT);
  const line = createProgram(gl, LINE_VERTEX, LINE_FRAGMENT);

  const buffer = () => gl.createBuffer()!;
  const buffers = {
    bodyPositions: buffer(), bodyNormals: buffer(), bodyIndices: buffer(),
    netPositions: buffer(), netNormals: buffer(), netColors: buffer(),
    yarns: buffer(), startYarns: buffer(), marks: buffer(),
  };
  const fill = (target: WebGLBuffer, data: AllowSharedBufferSource) => {
    gl.bindBuffer(gl.ARRAY_BUFFER, target);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.DYNAMIC_DRAW);
  };
  const attribute = (location: number, source: WebGLBuffer, type: number = gl.FLOAT) => {
    gl.bindBuffer(gl.ARRAY_BUFFER, source);
    gl.enableVertexAttribArray(location);
    gl.vertexAttribPointer(location, 3, type, type !== gl.FLOAT, 0, 0);
  };
  const vertexArray = (setup: () => void) => {
    const array = gl.createVertexArray();
    gl.bindVertexArray(array);
    setup();
    gl.bindVertexArray(null);
    return array;
  };
  const arrays = {
    body: vertexArray(() => {
      attribute(surface.attrib("aPosition"), buffers.bodyPositions);
      attribute(surface.attrib("aNormal"), buffers.bodyNormals);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers.bodyIndices);
    }),
    net: vertexArray(() => {
      attribute(surface.attrib("aPosition"), buffers.netPositions);
      attribute(surface.attrib("aNormal"), buffers.netNormals);
      attribute(surface.attrib("aColor"), buffers.netColors, gl.UNSIGNED_BYTE);
    }),
    yarns: vertexArray(() => attribute(line.attrib("aPosition"), buffers.yarns)),
    startYarns: vertexArray(() => attribute(line.attrib("aPosition"), buffers.startYarns)),
    marks: vertexArray(() => attribute(line.attrib("aPosition"), buffers.marks)),
  };
  const counts = { body: 0, net: 0, colors: 0, yarns: 0, startYarns: 0 };
  let marks: { color: Rgba; size: number }[] = [];
  let size = 1;

  gl.enable(gl.DEPTH_TEST);
  gl.depthFunc(gl.LEQUAL);
  gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.clearColor(0, 0, 0, 0);

  return {
    setBody(body) {
      size = body.size;
      fill(buffers.bodyPositions, body.positions);
      fill(buffers.bodyNormals, body.normals);
      gl.bindVertexArray(arrays.body);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, body.indices, gl.DYNAMIC_DRAW);
      gl.bindVertexArray(null);
      counts.body = body.indices.length;
    },
    setNet(net) {
      fill(buffers.netPositions, net.positions);
      fill(buffers.netNormals, net.normals);
      counts.net = net.positions.length / 3;
      const pieces: [number[], number[]] = [[], []];
      net.yarnStart.forEach((start, i) => {
        for (let k = 6 * i; k < 6 * i + 6; k++) pieces[start].push(net.yarnPositions[k]);
      });
      fill(buffers.yarns, new Float32Array(pieces[0]));
      fill(buffers.startYarns, new Float32Array(pieces[1]));
      counts.yarns = pieces[0].length / 3;
      counts.startYarns = pieces[1].length / 3;
    },
    setColors(colors) {
      fill(buffers.netColors, colors);
      counts.colors = colors.length / 3;
    },
    setMarks(start, spot) {
      const given = [
        { mark: start, color: START, size: 13 },
        { mark: spot, color: SPOT, size: 16 },
      ].flatMap(({ mark, ...look }) => (mark ? [{ mark, ...look }] : []));
      marks = given;
      fill(buffers.marks, new Float32Array(given.flatMap(({ mark }) => mark.at.map((v, d) => v + LIFT * size * mark.normal[d]))));
    },
    render(camera, frame) {
      resizeToDisplay(gl, canvas);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const aspect = canvas.width / canvas.height;
      const ratio = canvas.clientWidth > 0 ? canvas.width / canvas.clientWidth : 1;
      const view = viewOf(camera);
      const projection = perspective(FIELD_OF_VIEW, aspect, NEAR_PLANE, FAR_PLANE);
      const select = (program: typeof line) => {
        gl.useProgram(program.handle);
        gl.uniformMatrix4fv(program.uniform("uView"), false, view);
        gl.uniformMatrix4fv(program.uniform("uProjection"), false, projection);
        gl.uniform3fv(program.uniform("uCenter"), frame.center);
        gl.uniform1f(program.uniform("uScale"), drawnScale(frame, aspect));
      };

      select(surface);
      // Behind the lines that lie on it
      gl.enable(gl.POLYGON_OFFSET_FILL);
      gl.polygonOffset(1, 1);
      gl.uniform4fv(surface.uniform("uColor"), BODY);
      gl.uniform1f(surface.uniform("uSink"), SINK * size);
      gl.bindVertexArray(arrays.body);
      gl.drawElements(gl.TRIANGLES, counts.body, gl.UNSIGNED_INT, 0);
      // While new colours are on their way the old ones may be too few
      if (counts.colors === counts.net) {
        gl.uniform4f(surface.uniform("uColor"), 0, 0, 0, 0);
        gl.uniform1f(surface.uniform("uSink"), 0);
        gl.bindVertexArray(arrays.net);
        gl.drawArrays(gl.TRIANGLES, 0, counts.net);
      }
      gl.disable(gl.POLYGON_OFFSET_FILL);

      select(line);
      gl.enable(gl.BLEND);
      gl.uniform1f(line.uniform("uDot"), 0);
      gl.uniform2f(line.uniform("uShift"), 0, 0);
      gl.uniform4fv(line.uniform("uColor"), YARN);
      gl.bindVertexArray(arrays.yarns);
      gl.drawArrays(gl.LINES, 0, counts.yarns);
      // WebGL draws lines of one pixel: a thicker one is several side by side
      gl.uniform4fv(line.uniform("uColor"), START);
      gl.bindVertexArray(arrays.startYarns);
      const step = 0.6 * ratio;
      for (const [x, y] of [[-step, 0], [step, 0], [0, -step], [0, step]]) {
        gl.uniform2f(line.uniform("uShift"), x / canvas.width, y / canvas.height);
        gl.drawArrays(gl.LINES, 0, counts.startYarns);
      }
      gl.uniform2f(line.uniform("uShift"), 0, 0);
      gl.bindVertexArray(arrays.marks);
      marks.forEach((mark, i) => {
        gl.uniform1f(line.uniform("uSize"), mark.size * ratio);
        gl.uniform1f(line.uniform("uDot"), 0.72);
        gl.uniform4fv(line.uniform("uColor"), mark.color);
        gl.drawArrays(gl.POINTS, i, 1);
      });
      gl.disable(gl.BLEND);
      gl.bindVertexArray(null);
    },
    dispose() {
      for (const each of Object.values(buffers)) gl.deleteBuffer(each);
      for (const each of Object.values(arrays)) gl.deleteVertexArray(each);
      surface.dispose();
      line.dispose();
    },
  };
}

/** A canvas higher than wide shows less to the sides: all is drawn smaller. */
function drawnScale(frame: DrapingFrame, aspect: number): number {
  return frame.scale * Math.min(1, aspect);
}

/** The point of the canvas, in CSS pixels, next to which cell? The nearest corner
 *  in front, within the reach of a finger; `null` beside the body. */
export function pickCell(
  net: Pick<DrapedNetData, "positions" | "cells">,
  camera: OrbitCamera,
  frame: DrapingFrame,
  at: { x: number; y: number },
  view: { width: number; height: number },
): number | null {
  const m = viewProjectionOf(camera, view.width / view.height);
  const scale = drawnScale(frame, view.width / view.height);
  const corner = (i: number) => {
    const p = [0, 1, 2].map((d) => (net.positions[3 * i + d] - frame.center[d]) * scale);
    const row = (r: number) => m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r];
    const w = row(3);
    return { x: ((row(0) / w + 1) / 2) * view.width, y: ((1 - row(1) / w) / 2) * view.height, depth: w };
  };
  let best: { cell: number; depth: number } | null = null;
  for (let i = 0; i < net.cells.length; i += 3) {
    const [a, b, c] = [corner(i), corner(i + 1), corner(i + 2)];
    const side = (p: typeof a, q: typeof a) => (q.x - p.x) * (at.y - p.y) - (q.y - p.y) * (at.x - p.x);
    const [s, u, v] = [side(a, b), side(b, c), side(c, a)];
    if ((s < 0 || u < 0 || v < 0) && (s > 0 || u > 0 || v > 0)) continue;
    const depth = (a.depth + b.depth + c.depth) / 3;
    if (!best || depth < best.depth) best = { cell: net.cells[i], depth };
  }
  return best?.cell ?? null;
}
