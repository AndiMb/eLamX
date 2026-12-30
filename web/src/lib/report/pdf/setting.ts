// How a table is set: indices below the line, and where it breaks.

/** A part of a symbol: an index, or a letter under a bar (a mean). */
export interface Piece {
  text: string;
  sub?: true;
  bar?: true;
}

/**
 * The core's plain notation taken apart: `σ_r,max` and `n_crit [N/mm]` carry
 * an index up to the next space, slash or bracket. The bar over a mean is a
 * combining character, which a PDF would put beside its letter. A text that
 * can hold a name has bars only: `Panel_2` is no symbol.
 */
export function notationPieces(text: string, indices = true): Piece[] {
  const pieces: Piece[] = [];
  let rest = 0;
  for (const match of text.matchAll(/_([^\s/()[\]]+)|(.)\u0304/gu)) {
    if (match[1] && !indices) continue;
    if (match.index > rest) pieces.push({ text: text.slice(rest, match.index) });
    pieces.push(match[1] ? { text: match[1], sub: true } : { text: match[2], bar: true });
    rest = match.index + match[0].length;
  }
  if (rest < text.length) pieces.push({ text: text.slice(rest) });
  return pieces;
}

/** Fewer rows than this look lost at the foot of a page, or on top of one. */
const FIRST_ROWS = 4;
const LAST_ROWS = 3;

/** How many rows of a table stand on the page it begins on, given the room
 *  below its header there and on an empty page; none: it begins on the next.
 *  Notes that have no room left under the last row take some rows along. */
export function rowsOnThisPage(heights: readonly number[], room: number, emptyPage: number, notes = 0): number {
  let fitting = 0;
  let used = 0;
  while (fitting < heights.length && used + heights[fitting] <= room) used += heights[fitting++];
  if (fitting === heights.length) {
    if (used + notes <= room) return fitting;
    const divided = fitting - LAST_ROWS;
    if (divided >= FIRST_ROWS) return divided;
    return room < emptyPage && used + notes <= emptyPage ? 0 : fitting;
  }
  const kept = Math.min(fitting, heights.length - LAST_ROWS);
  // An empty page has no better one to leave it to.
  if (kept < FIRST_ROWS) return room < emptyPage ? 0 : fitting;
  return kept;
}

/** What has to fit under a heading, in mm: the longest table that is not
 *  divided, with its title and header - and its notes, which it does not leave
 *  behind; else a few lines. */
export function roomUnderHeading(rows?: number, notes = 0): number {
  if (rows === undefined) return 25;
  return 48 + (rows < FIRST_ROWS + LAST_ROWS ? notes : 0);
}
