// Times every calculation in headless Chromium with a slowed-down processor:
// node bench/browser.mjs <package> <chromium> [slowdown, 5] [name part]
// Four to six times slower than a desktop is what a middle-class phone is.
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const [folder, browser, slowdown = "5", part = ""] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url));
const files = {
  "/": ["text/html", () => "<!doctype html><title>bench</title>"],
  "/cases.mjs": ["text/javascript", () => readFileSync(`${here}/cases.mjs`)],
  "/elamx_wasm.js": ["text/javascript", () => readFileSync(`${folder}/elamx_wasm.js`)],
  "/elamx_wasm_bg.wasm": ["application/wasm", () => readFileSync(`${folder}/elamx_wasm_bg.wasm`)],
};
const server = createServer((request, response) => {
  const file = files[request.url];
  response.writeHead(file ? 200 : 404, { "content-type": file?.[0] ?? "text/plain" });
  response.end(file?.[1]());
}).listen(0, "127.0.0.1");
await new Promise((done) => server.once("listening", done));

const profile = resolve(here, "../../target/bench-browser");
mkdirSync(profile, { recursive: true });
const chromium = spawn(browser, ["--headless", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const address = await new Promise((done, fail) => {
  let text = "";
  chromium.stderr.on("data", (data) => {
    text += data;
    const found = /ws:\/\/\S+/.exec(text);
    if (found) done(new URL(found[0]));
  });
  chromium.once("exit", () => fail(new Error(text)));
});
const [page] = (await (await fetch(`http://${address.host}/json`)).json()).filter((t) => t.type === "page");
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((done) => (socket.onopen = done));
const waiting = new Map();
socket.onmessage = ({ data }) => {
  const message = JSON.parse(data);
  waiting.get(message.id)?.(message);
};
let id = 0;
const send = (method, params = {}) =>
  new Promise((done, fail) => {
    waiting.set(++id, (m) => (m.error ? fail(new Error(m.error.message)) : done(m.result)));
    socket.send(JSON.stringify({ id, method, params }));
  });
const evaluate = async (expression) => {
  const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
};
try {
  await send("Page.enable");
  await send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/` });
  await new Promise((done) => setTimeout(done, 500));
  await send("Emulation.setCPUThrottlingRate", { rate: Number(slowdown) });
  const start = await evaluate(`(async () => {
    const begin = performance.now();
    window.core = await import("/elamx_wasm.js");
    await core.default();
    const done = performance.now() - begin;
    Object.assign(window, await import("/cases.mjs"));
    return done;
  })()`);
  console.log(`${slowdown} times slower: started in ${start.toFixed(1)} ms`);
  const names = await evaluate(`cases.map((c) => c.name)`);
  for (const [index, name] of names.entries()) {
    if (!name.includes(part)) continue;
    const line = await evaluate(`(() => { try { const t = time(core, cases[${index}], 1500);
      return \`\${t.ms.toFixed(1).padStart(10)} ms  least \${t.least.toFixed(1).padStart(8)} ms  first \${t.first.toFixed(1).padStart(8)} ms\`;
    } catch (error) { return "failed: " + error; } })()`);
    console.log(`${name.padEnd(42)}${line}`);
  }
} finally {
  socket.close();
  chromium.kill();
  server.close();
}
