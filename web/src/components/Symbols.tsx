import type { ReactNode } from "react";

const INDEXED = /(\p{L}+)_([\p{L}\d]+(?:,[\p{L}\d]+)?)/gu;

/** A text with its symbols set: "j_A" as j with an index A. The catalogs are
 *  plain text and write it with an underscore. */
export function Symbols({ children }: { children: string }) {
  const parts: ReactNode[] = [];
  let end = 0;
  for (const found of children.matchAll(INDEXED)) {
    parts.push(children.slice(end, found.index), found[1], <sub key={found.index}>{found[2]}</sub>);
    end = found.index + found[0].length;
  }
  return <>{[...parts, children.slice(end)]}</>;
}
