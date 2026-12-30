// Where a caption goes when the spot it belongs to is taken.
//
// The captions are placed by projection, the axis cross and the line with the
// exaggeration sit in the corners, and the two know nothing of each other: a
// load on the lower right edge wrote its value across the axis cross.

export interface CaptionBox {
  text: string;
  /** Centre, in CSS pixels from the canvas' upper left. */
  x: number;
  y: number;
}

interface Rect {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

const GAP = 4;
const HEIGHT = 20;
/** The width of a caption, estimated: the text is short and its font fixed,
 *  and measuring it would need a second layout per frame of a drag. */
const widthOf = (text: string) => text.length * 6.6 + 12;

const boxOf = (x: number, y: number, width: number): Rect => ({
  left: x - width / 2,
  right: x + width / 2,
  top: y - HEIGHT / 2,
  bottom: y + HEIGHT / 2,
});

const overlap = (a: Rect, b: Rect) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;

/** What is written over the canvas already: the axis cross in the lower
 *  right corner and the exaggeration in the lower left. */
function taken(width: number, height: number): Rect[] {
  return [
    { left: width - 74, right: width, top: height - 74, bottom: height },
    { left: 0, right: 200, top: height - 34, bottom: height },
  ];
}

/** The same captions, each moved the shortest way inside the canvas and clear
 *  of the corners and of the captions before it. */
export function placeCaptions<T extends CaptionBox>(captions: readonly T[], width: number, height: number): T[] {
  const occupied = taken(width, height);
  return captions.map((caption) => {
    const w = widthOf(caption.text);
    const inside = (x: number, y: number) => ({
      x: Math.min(Math.max(x, w / 2 + GAP), Math.max(width - w / 2 - GAP, w / 2 + GAP)),
      y: Math.min(Math.max(y, HEIGHT / 2 + GAP), height - HEIGHT / 2 - GAP),
    });
    const wanted = inside(caption.x, caption.y);
    const free = (p: { x: number; y: number }) => !occupied.some((rect) => overlap(boxOf(p.x, p.y, w), rect));
    const candidates = [
      wanted,
      ...occupied.flatMap((rect) => [
        inside(wanted.x, rect.top - HEIGHT / 2 - GAP),
        inside(wanted.x, rect.bottom + HEIGHT / 2 + GAP),
        inside(rect.left - w / 2 - GAP, wanted.y),
        inside(rect.right + w / 2 + GAP, wanted.y),
      ]),
    ].filter(free);
    const distance = (p: { x: number; y: number }) => Math.hypot(p.x - caption.x, p.y - caption.y);
    const best = candidates.reduce((a, b) => (distance(b) < distance(a) ? b : a), candidates[0] ?? wanted);
    occupied.push(boxOf(best.x, best.y, w));
    return { ...caption, ...best };
  });
}
