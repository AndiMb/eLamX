/** Room around the pattern, in pixels, and below it for a line of text. */
const MARGIN = 14;
const BELOW = 24;

/** The ends of the straight line that yarn pieces make in the flat pattern. */
export function yarnLine(pieces: Float32Array, start: Uint8Array, weft: boolean): [[number, number], [number, number]] | null {
  let ends: [[number, number], [number, number]] | null = null;
  start.forEach((isStart, i) => {
    const [x0, y0, x1, y1] = pieces.subarray(4 * i, 4 * i + 4);
    // The warp through the start point is the x axis of the pattern
    if (!isStart || Math.abs(y1 - y0) > 1e-3 !== weft) return;
    for (const p of [[x0, y0], [x1, y1]] as [number, number][]) {
      const along = weft ? p[1] : p[0];
      if (!ends) ends = [p, p];
      else if (along < ends[0][weft ? 1 : 0]) ends = [p, ends[1]];
      else if (along > ends[1][weft ? 1 : 0]) ends = [ends[0], p];
    }
  });
  return ends;
}

/** Where the flat pattern stands in a picture of `width` by `height`: as large as
 *  it fits, y upwards, the warp under its angle. */
export function patternView(pattern: Float32Array, warpAngle: number, width: number, height: number) {
  const angle = (warpAngle * Math.PI) / 180;
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const low = [Infinity, Infinity];
  const high = [-Infinity, -Infinity];
  for (let i = 0; i < pattern.length; i += 2) {
    [c * pattern[i] - s * pattern[i + 1], s * pattern[i] + c * pattern[i + 1]].forEach((v, d) => {
      low[d] = Math.min(low[d], v);
      high[d] = Math.max(high[d], v);
    });
  }
  const scale = Math.max(
    1e-6,
    Math.min((width - 2 * MARGIN) / Math.max(high[0] - low[0], 1e-6), (height - MARGIN - BELOW) / Math.max(high[1] - low[1], 1e-6)),
  );
  const [mx, my] = low.map((v, d) => (v + high[d]) / 2);
  const middle = (height + MARGIN - BELOW) / 2;
  return {
    toScreen: (x: number, y: number): [number, number] => [
      width / 2 + scale * (c * x - s * y - mx),
      middle - scale * (s * x + c * y - my),
    ],
    toPattern: (px: number, py: number): [number, number] => {
      const x = (px - width / 2) / scale + mx;
      const y = (middle - py) / scale + my;
      return [c * x + s * y, -s * x + c * y];
    },
  };
}
