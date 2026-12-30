import { useEffect, useState } from "react";

// Minimal replacement for react-katex: that package pulls in its own nested
// katex@0.16.47 dependency (separate from the katex@0.17.0 this project
// installs directly), and the resulting duplicate-package situation broke
// Vite's dependency pre-bundling badly enough that formulas rendered with
// mangled/truncated macro names (e.g. "\dfrac{a}{b}" -> stray red "\d" error
// tokens plus literal "frac", braces dropped) - reproducible even after
// clearing Vite's cache and forcing `optimizeDeps.include: ['katex']`. Since
// react-katex is a ~15-line wrapper around `katex.renderToString`, calling
// that directly removes the duplicate dependency (and the bug) entirely.
//
// KaTeX, its stylesheet and its fonts are a fifth of the program and stand
// behind panels that are closed at first, so they come with the first formula.
// Until then, and should they not come at all, the formula's source stands in:
// it is no reason to take the page down.
type Render = typeof import("../lib/katex").render;
let loaded: Render | null = null;

export function BlockMath({ math }: { math: string }) {
  const [render, setRender] = useState<{ fn: Render } | null>(() => (loaded ? { fn: loaded } : null));

  useEffect(() => {
    if (render) return;
    let current = true;
    import("../lib/katex").then(
      (m) => {
        loaded = m.render;
        if (current) setRender({ fn: m.render });
      },
      (error: unknown) => console.error(error),
    );
    return () => {
      current = false;
    };
  }, [render]);

  if (!render) return <pre className="katex-block">{math}</pre>;
  // Safe to inject here: the inputs are always our own authored formula
  // strings, never user-supplied text.
  // eslint-disable-next-line react/no-danger
  return <div className="katex-block" dangerouslySetInnerHTML={{ __html: render.fn(math) }} />;
}
