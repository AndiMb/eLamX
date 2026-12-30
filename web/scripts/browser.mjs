// The browser that is on the machine, headless and over its own debugging
// protocol - Chrome or Edge, no package needed. For check-web.mjs.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const CANDIDATES = [
  process.env.CHROME_PATH,
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
];

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export async function launch() {
  const executable = CANDIDATES.find((file) => file && existsSync(file));
  if (!executable) throw new Error("no Chrome or Edge found; set CHROME_PATH");
  const profile = await mkdtemp(path.join(fileURLToPath(new URL("../node_modules/", import.meta.url)), ".browser-"));
  const child = spawn(
    executable,
    [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-extensions",
      "--disable-background-networking",
      ...(process.env.CI ? ["--no-sandbox"] : []),
      "about:blank",
    ],
    { stdio: "ignore" },
  );
  let port = null;
  for (let i = 0; i < 100 && !port; i++) {
    await sleep(100);
    port = (await readFile(path.join(profile, "DevToolsActivePort"), "utf8").catch(() => "")).split("\n")[0];
  }
  if (!port) throw new Error("the browser did not start");
  const pages = [];
  return {
    async page(options) {
      const page = await openPage(port, options);
      pages.push(page);
      return page;
    },
    async close() {
      await pages[0]?.send("Browser.close").catch(() => {});
      await Promise.race([new Promise((resolve) => child.once("exit", resolve)), sleep(3000)]);
      child.kill();
      await rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }).catch(() => {});
    },
  };
}

async function openPage(port, { width = 1440, height = 900, mobile = false, cpu = 1, language = "de", dark = false } = {}) {
  const target = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" })).json();
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  let id = 0;
  const waiting = new Map();
  const requests = [];
  const problems = [];
  socket.onclose = () => {
    for (const { reject } of waiting.values()) reject(new Error("browser closed"));
    waiting.clear();
  };
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) {
      const { resolve, reject } = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) reject(new Error(message.error.message));
      else resolve(message.result);
    } else if (message.method === "Network.requestWillBeSent") {
      requests.push(message.params.request.url);
    } else if (message.method === "Target.attachedToTarget") {
      // Workers load files of their own; without this they go unseen.
      const { sessionId } = message.params;
      void send("Network.enable", {}, sessionId).catch(() => {});
      void send("Runtime.enable", {}, sessionId).catch(() => {});
      void send("Runtime.runIfWaitingForDebugger", {}, sessionId).catch(() => {});
    } else if (message.method === "Runtime.exceptionThrown") {
      problems.push(message.params.exceptionDetails.exception?.description ?? message.params.exceptionDetails.text);
    } else if (message.method === "Log.entryAdded" && message.params.entry.level === "error") {
      problems.push(`${message.params.entry.text} ${message.params.entry.url ?? ""}`);
    }
  };
  const send = (method, params = {}, sessionId = undefined) =>
    new Promise((resolve, reject) => {
      waiting.set(++id, { resolve, reject });
      socket.send(JSON.stringify({ id, method, params, sessionId }));
    });

  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send("Runtime.evaluate", {
      expression,
      awaitPromise: true,
      returnByValue: true,
      userGesture: true,
    });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };

  for (const domain of ["Page", "Network", "Runtime", "Log"]) await send(`${domain}.enable`);
  await send("Target.setAutoAttach", { autoAttach: true, waitForDebuggerOnStart: true, flatten: true });
  await send("Emulation.setDeviceMetricsOverride", { width, height, mobile, deviceScaleFactor: mobile ? 2 : 1 });
  if (mobile) await send("Emulation.setTouchEmulationEnabled", { enabled: true });
  if (cpu > 1) await send("Emulation.setCPUThrottlingRate", { rate: cpu });
  await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: dark ? "dark" : "light" }] });
  await send("Page.addScriptToEvaluateOnNewDocument", {
    source: `Object.defineProperty(navigator, "languages", { get: () => [${JSON.stringify(language)}] });`,
  });

  return {
    send,
    evaluate,
    requests,
    problems,
    goto: (url) => send("Page.navigate", { url }),
    reload: () => send("Page.reload"),
    /** Waits until `expression` is truthy and returns its value. */
    async until(expression, what = expression, timeoutMs = 30_000) {
      const end = Date.now() + timeoutMs;
      while (Date.now() < end) {
        // An element cannot be handed over; that it is there can.
        const value = await evaluate(`(async () => { const v = await (${expression}); return v instanceof Node ? true : v; })()`).catch(() => null);
        if (value) return value;
        await sleep(100);
      }
      const shown = await evaluate("document.body.innerText").catch(() => "");
      throw new Error(`timed out waiting for: ${what}\n${problems.join("\n")}\n--- shown ---\n${shown.slice(0, 1500)}`);
    },
    async screenshot() {
      const { data } = await send("Page.captureScreenshot", { format: "png" });
      return Buffer.from(data, "base64");
    },
  };
}
