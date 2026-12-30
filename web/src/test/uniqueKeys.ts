// React's JSX runtime for the tests, with one more demand: the keys in a list
// have to differ. React only warns about it, and only in a browser, while a
// list with the same key twice keeps elements of an earlier selection on the
// page - the comparison showed reserve factors of another load that way.
import { createRequire } from "node:module";

const runtime = createRequire(import.meta.url)("react/jsx-dev-runtime") as {
  Fragment: symbol;
  jsxDEV: (type: unknown, props: { children?: unknown }, ...rest: unknown[]) => unknown;
};

export function checkKeys(children: unknown, parent: unknown): void {
  if (!Array.isArray(children)) return;
  const seen = new Set<string>();
  for (const child of children as unknown[]) {
    checkKeys(child, parent);
    const key = (child as { key?: string | null } | null)?.key;
    if (typeof key !== "string") continue;
    if (seen.has(key)) {
      const name = typeof parent === "function" ? parent.name : String(parent);
      throw new Error(`Encountered two children with the same key, "${key}", in <${name}>`);
    }
    seen.add(key);
  }
}

export const Fragment = runtime.Fragment;
export function jsxDEV(type: unknown, props: { children?: unknown }, ...rest: unknown[]): unknown {
  checkKeys(props.children, type);
  return runtime.jsxDEV(type, props, ...rest);
}
export const jsx = (type: unknown, props: { children?: unknown }, key?: string) => jsxDEV(type, props, key, false);
export const jsxs = (type: unknown, props: { children?: unknown }, key?: string) => jsxDEV(type, props, key, true);
