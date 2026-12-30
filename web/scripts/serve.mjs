// A static file server for a built `dist/`, as plain as the ones it will meet:
// files under a path, a few content types, nothing else.
//
//   node scripts/serve.mjs [--base /eLamX/] [--port 4180] [--gzip] [--slow]
//
// `--slow` holds back what it sends to 1.6 Mbit/s and 150 ms, for everyone who
// asks. The browser's own throttling leaves out what a worker loads, and the
// calculation core - most of a first visit - is loaded by one.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { gzipSync } from "node:zlib";
import { fileURLToPath } from "node:url";

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".wasm": "application/wasm",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
};
const COMPRESSED = new Set([".html", ".js", ".css", ".json", ".webmanifest", ".wasm", ".svg", ".txt"]);

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Starts a server; `log` collects one entry per request. */
export async function serve({ root, base = "/", port = 0, gzip = false, bytesPerSecond = 0, latencyMs = 0 }) {
  const log = [];
  const zipped = new Map();
  let free = 0; // when the shared line is next idle, in ms

  const server = createServer(async (request, response) => {
    const url = new URL(request.url, "http://localhost");
    const entry = { path: url.pathname, status: 200, bytes: 0 };
    log.push(entry);
    if (latencyMs) await sleep(latencyMs);
    let file = decodeURIComponent(url.pathname);
    if (`${file}/` === base) {
      response.writeHead(301, { Location: base }).end();
      return;
    }
    let body = null;
    if (file.startsWith(base)) {
      file = path.join(root, file.slice(base.length) || "index.html");
      if (!path.relative(root, file).startsWith("..")) body = await readFile(file).catch(() => null);
    }
    if (body === null) {
      entry.status = 404;
      response.writeHead(404, { "Content-Type": "text/plain" }).end("Not found");
      return;
    }
    const type = path.extname(file);
    // No-cache, not no-store: what a server does that was never set up for this
    // app, except that a changed file is always noticed.
    const headers = { "Content-Type": TYPES[type] ?? "application/octet-stream", "Cache-Control": "no-cache" };
    if (gzip && COMPRESSED.has(type) && /\bgzip\b/.test(request.headers["accept-encoding"] ?? "")) {
      if (!zipped.has(file)) zipped.set(file, gzipSync(body));
      body = zipped.get(file);
      headers["Content-Encoding"] = "gzip";
    }
    headers["Content-Length"] = body.length;
    entry.bytes = body.length;
    response.writeHead(200, headers);
    if (!bytesPerSecond) {
      response.end(body);
      return;
    }
    const chunk = 8 * 1024;
    for (let at = 0; at < body.length && !response.destroyed; at += chunk) {
      const part = body.subarray(at, at + chunk);
      // A timer that rings late is made up for; an idle line saves nothing up.
      if (performance.now() - free > 100) free = performance.now();
      free += (part.length / bytesPerSecond) * 1000;
      const wait = free - performance.now();
      if (wait > 1) await sleep(wait);
      response.write(part);
    }
    response.end();
  });
  await new Promise((resolve) => server.listen(port, "127.0.0.1", resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}${base}`,
    log,
    setRoot: (next) => {
      root = next;
      zipped.clear();
    },
    close: () => {
      server.closeAllConnections();
      return new Promise((resolve) => server.close(resolve));
    },
  };
}

export const SLOW = { bytesPerSecond: 200_000, latencyMs: 150 };

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const option = (name, fallback) => {
    const at = process.argv.indexOf(`--${name}`);
    return at < 0 ? fallback : process.argv[at + 1];
  };
  const server = await serve({
    root: fileURLToPath(new URL("../dist", import.meta.url)),
    base: option("base", "/eLamX/"),
    port: Number(option("port", 4180)),
    gzip: process.argv.includes("--gzip"),
    ...(process.argv.includes("--slow") ? SLOW : {}),
  });
  console.log(server.url);
}
