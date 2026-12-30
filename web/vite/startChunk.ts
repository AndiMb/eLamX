import { fileURLToPath } from "node:url";

interface Graph {
  getModuleInfo(id: string): { importedIds: readonly string[] } | null;
}

const source = (file: string) => fileURLToPath(new URL(`../src/${file}`, import.meta.url)).replaceAll("\\", "/");

function reachedFrom(id: string, graph: Graph): Set<string> {
  const reached = new Set<string>();
  const next = [id];
  while (next.length > 0) {
    const at = next.pop()!;
    if (reached.has(at)) continue;
    reached.add(at);
    next.push(...(graph.getModuleInfo(at)?.importedIds ?? []));
  }
  return reached;
}

/**
 * Puts everything a start needs into two files: what loads the language, and
 * the app.
 *
 * Left alone, the bundler makes a file of its own for every small module that
 * two pages share, and a start would fetch forty of them - on a server that
 * sends one file at a time per connection, each waits its turn.
 *
 * What the first file needs stays out of the second: the app's modules run as
 * soon as their file is loaded, and they may not before there is a language.
 */
export function startChunks() {
  let language: Set<string> | null = null;
  let app: Set<string> | null = null;
  return [
    {
      priority: 2,
      name(id: string, graph: Graph) {
        language ??= reachedFrom(source("i18n/index.tsx"), graph);
        return language.has(id) ? "language" : null;
      },
    },
    {
      priority: 1,
      name(id: string, graph: Graph) {
        app ??= reachedFrom(source("start.tsx"), graph);
        return app.has(id) ? "start" : null;
      },
    },
  ];
}
