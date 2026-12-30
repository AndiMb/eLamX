// Drawing only what is a number.
//
// JSON writes "not a number" and infinity as `null`, and `null` counts as 0 in
// every sum, `Math.min` and comparison. A chart that did not ask drew such a
// value at zero - a curve along the axis where there is no result at all.

export function isNumber(value: number | null | undefined): value is number {
  return value !== null && value !== undefined && Number.isFinite(value);
}

/** An SVG path through `count` points; a point without a number breaks it. */
export function gapPath(count: number, at: (index: number) => readonly [number, number] | null): string {
  const parts: string[] = [];
  let pen = false;
  for (let i = 0; i < count; i++) {
    const p = at(i);
    if (p) parts.push(`${pen ? "L" : "M"}${p[0].toFixed(2)},${p[1].toFixed(2)}`);
    pen = p !== null;
  }
  return parts.join(" ");
}
