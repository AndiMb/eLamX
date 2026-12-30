// Reads what vite/packCore.ts writes: the calculation core with every
// longer repetition replaced by a reference, and gzip over the rest.
//
// gzip alone looks back 32 kB, and the core holds the same tables several
// times, further apart than that. Taking those out first makes the download a
// quarter smaller than gzip does - and because the file arrives packed, it does
// so on every server, also on one that compresses nothing.

/** The core's bytes from a packed file. Throws on anything it cannot have
 *  written itself, rather than hand on half a module. */
export async function unpackCore(packed: ArrayBuffer | Uint8Array<ArrayBuffer>): Promise<Uint8Array<ArrayBuffer>> {
  const stream = new Blob([packed]).stream().pipeThrough(new DecompressionStream("gzip"));
  const data = new Uint8Array(await new Response(stream).arrayBuffer());
  let at = 0;
  const number = () => {
    let value = 0;
    let scale = 1;
    for (;;) {
      if (at >= data.length) throw new Error("the packed core is cut off");
      const byte = data[at++];
      value += (byte & 127) * scale;
      if (byte < 128) return value;
      scale *= 128;
    }
  };

  const out = new Uint8Array(number());
  let literal = number(); // where the bytes that occur first begin
  let end = 0;
  while (end < out.length) {
    const fresh = number();
    out.set(data.subarray(literal, literal + fresh), end);
    literal += fresh;
    end += fresh;
    const length = number();
    if (length === 0) continue;
    const from = number();
    // Never overlapping: the packer takes whole earlier runs only.
    if (from + length > end) throw new Error("the packed core is damaged");
    out.copyWithin(end, from, from + length);
    end += length;
  }
  if (end !== out.length || literal !== data.length) throw new Error("the packed core is damaged");
  return out;
}
