// KaTeX with what it needs to look right, as one chunk - see
// components/Math.tsx, the only place that loads it.
import katex from "katex";
import "katex/dist/katex.min.css";

const rendered = new Map<string, string>();

/** A display formula as HTML. */
export function render(math: string): string {
  let html = rendered.get(math);
  if (html === undefined) {
    try {
      html = katex.renderToString(math, { displayMode: true, throwOnError: false });
    } catch (error) {
      // KaTeX's messages quote the formula, so they are escaped like any text
      // - the one piece of this HTML that KaTeX did not write itself.
      html = `<span class="katex-error">${escapeHtml(String(error))}</span>`;
    }
    // The numbers in a formula change with every keystroke.
    if (rendered.size > 200) rendered.clear();
    rendered.set(math, html);
  }
  return html;
}

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}
