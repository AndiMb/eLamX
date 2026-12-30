// The text of an XML file from its bytes, in the encoding the file names.

/** The encoding cannot be read, or the bytes are not in it. */
export class EncodingError extends Error {
  readonly encoding: string;
  constructor(encoding: string) {
    super(`not readable as ${encoding}`);
    this.encoding = encoding;
  }
}

/** eLamX writes UTF-8. A file that went through another program can be in
 *  what its first line says; without one XML is UTF-8. */
export function decodeXml(bytes: Uint8Array): string {
  const start = new TextDecoder("latin1").decode(bytes.subarray(0, 200));
  const marked = bytes[0] === 0xff && bytes[1] === 0xfe ? "utf-16le" : bytes[0] === 0xfe && bytes[1] === 0xff ? "utf-16be" : null;
  const encoding = marked ?? /^(?:ï»¿)?<\?xml[^>]*\sencoding\s*=\s*["']([\w.:-]+)["']/.exec(start)?.[1] ?? "utf-8";
  try {
    return new TextDecoder(encoding, { fatal: true }).decode(bytes);
  } catch {
    throw new EncodingError(encoding);
  }
}
