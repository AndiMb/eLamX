import { describe, expect, it } from "vitest";
import { decodeXml, EncodingError } from "./decodeXml";

const latin = (text: string) => Uint8Array.from(text, (c) => c.charCodeAt(0));
const file = (encoding: string) => `<?xml version="1.0" encoding="${encoding}"?><elamx><material name="Härter"/></elamx>`;

describe("decodeXml", () => {
  it("reads a file in the encoding it names", () => {
    expect(decodeXml(latin(file("ISO-8859-1")))).toContain("Härter");
    expect(decodeXml(latin(file("windows-1252")))).toContain("Härter");
    expect(decodeXml(new TextEncoder().encode(file("UTF-8")))).toContain("Härter");
    expect(decodeXml(new TextEncoder().encode('<elamx name="Härter"/>'))).toContain("Härter");
  });

  it("refuses bytes that are not in it, rather than losing letters", () => {
    expect(() => decodeXml(latin(file("UTF-8")))).toThrow(EncodingError);
    expect(() => decodeXml(latin(file("klingon-1")))).toThrow(EncodingError);
  });
});
