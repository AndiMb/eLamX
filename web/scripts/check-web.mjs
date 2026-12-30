// Checks a finished build the way it will be used: from a plain static server,
// under a path, in the browser that is on the machine.
//
//   npm run build && npm run check:web
//
// - The first visit calculates, and asks nobody but its own server.
// - After it, everything works with the server gone - every page, the
//   formulas, the report, a second worker.
// - A new version waits until it is accepted, never mixes with the old one,
//   and costs nothing that was entered.
// - An installed file that is not the one that was built is refused.
import { cp, mkdtemp, readdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { build } from "vite";
import { launch } from "./browser.mjs";
import { serve } from "./serve.mjs";

const WEB = fileURLToPath(new URL("..", import.meta.url));
const DIST = path.join(WEB, "dist");
const BASE = "/eLamX/";
const NEXT = "99.0.0";

/** Most a start may load before its first result, as a server that compresses
 *  sends it. At 1.6 Mbit/s 100 kB are half a second. */
const START_BUDGET = 450_000;

const RESULT = `document.querySelector(".result-line:not(.stale)")?.textContent.match(/RF.*?(\\d+[.,]\\d+)/)?.[1]`;
/** What the service worker holds complete, from its own list. */
const STORED = `(async () => {
  const reg = await navigator.serviceWorker.getRegistration();
  if (!reg?.active || !navigator.serviceWorker.controller) return 0;
  const names = (await caches.keys()).filter((n) => n.startsWith("elamx:"));
  return (await (await caches.open(names.at(-1))).keys()).length;
})()`;

let failed = 0;
function check(what, ok, detail = "") {
  if (!ok) failed++;
  console.log(`${ok ? "ok  " : "FAIL"}  ${what}${detail === "" ? "" : `  (${detail})`}`);
}

async function filesOf(dir) {
  const names = await readdir(dir, { recursive: true });
  const files = [];
  for (const name of names) if ((await stat(path.join(dir, name))).isFile()) files.push(name.replaceAll("\\", "/"));
  return files;
}

async function openAbout(page) {
  await page.evaluate(`document.querySelector(".topbar-menu").click()`);
  await page.until(`(() => {
    const item = [...document.querySelectorAll("[role=menuitem], .menu button, [popover] button")].find((b) => /Version \\d/.test(b.textContent));
    item?.click();
    return !!item;
  })()`, "the menu's entry for the version");
  return page.until(`document.querySelector(".about-dialog")?.innerText`, "the window about the program");
}

async function main() {
  const work = await mkdtemp(path.join(WEB, "node_modules", ".check-"));
  const files = await filesOf(DIST);
  const { version } = JSON.parse(await readFile(path.join(WEB, "package.json"), "utf8"));
  let server = await serve({ root: DIST, base: BASE });
  const port = Number(new URL(server.url).port);
  const browser = await launch();
  try {
    // --- first visit -------------------------------------------------------
    const page = await browser.page({ width: 390, height: 844, mobile: true });
    await page.goto(server.url);
    const first = await page.until(RESULT, "a first result");
    check("the first visit calculates", first === "1,481", `RF ${first}`);
    const start = new Set(server.log.filter((r) => r.status === 200).map((r) => r.path.slice(BASE.length) || "index.html"));
    let weight = 0;
    for (const file of start) {
      // Asked for when the first result is there, which may be just now.
      if (file.includes("core-full")) continue;
      const body = await readFile(path.join(DIST, file));
      weight += file.endsWith(".bin") ? body.length : gzipSync(body).length;
    }
    check("the start stays within its budget", weight <= START_BUDGET, `${Math.round(weight / 1000)} of ${START_BUDGET / 1000} kB`);
    check("it needs no page that is loaded later", ![...start].some((f) => /katex|Laminate|generate/i.test(f)));

    await page.until(`${STORED}.then((n) => n >= ${files.length - 1})`, "everything stored", 60_000);
    check("everything is stored for use without a network", true, `${files.length - 1} files`);
    const missing = server.log.filter((r) => r.status !== 200);
    check("nothing was asked for that is not there", missing.length === 0, missing.map((r) => r.path).join(" "));

    // --- without a network -------------------------------------------------
    await server.close();
    await page.reload();
    check("it starts and calculates without a server", (await page.until(RESULT, "a result offline")) === "1,481");
    const about = await openAbout(page);
    check("it says which version it is, and that it is stored", about.includes(version) && about.includes("Vollständig"));
    await page.evaluate(`document.querySelector(".about-dialog details summary").click()`);
    await page.until(`document.querySelector(".about-dialog details pre").textContent.includes("GNU GENERAL PUBLIC LICENSE")`, "the licence");
    check("the licence can be read offline", true);
    await page.evaluate(`document.querySelector(".about-dialog").close()`);

    const laminate = await page.evaluate(`JSON.parse(localStorage.getItem("elamx.lastPlace"))?.laminateId ?? location.hash.split("/")[2]`);
    const material = await page.evaluate(`JSON.parse(localStorage.getItem("elamx.materials") ?? "null")?.[0].id ?? "material-1"`);
    const modules = await readdir(path.join(WEB, "src", "modules"));
    const routes = [];
    for (const file of modules.filter((name) => !/^(index|types|modules\.test)\.ts$/.test(name))) {
      const text = await readFile(path.join(WEB, "src", "modules", file), "utf8");
      if (/Content: null/.test(text)) continue;
      const id = file.replace(".ts", "");
      // Those of a laminate are added below, as their address alone adds none.
      if (/scope: "laminate"/.test(text)) continue;
      routes.push(
        /scope: "material"/.test(text)
            ? `/materials/${material}/modules/${id}`
            : `/modules/${id}`,
      );
    }
    routes.push(`/laminates/${laminate}`, "/materials/database", "/settings/format");
    const broken = [];
    const ITEMS = `[...document.querySelectorAll("[role=menuitem]")]`;
    const openAdd = async () => {
      await page.evaluate(`location.hash = "/laminates/${laminate}/modules/clt"`);
      // Pressed again while no menu is open: the page before may still be there,
      // and its menu goes with it.
      return page.until(
        `(() => {
          if (!location.hash.includes("/modules/clt") || !document.querySelector(".result-line")) return 0;
          if (!document.querySelector("[role=menu]:popover-open")) document.querySelector(".calculation-tabs .add, .calculation-tabs .add button")?.click();
          return ${ITEMS}.length;
        })()`,
        "the calculations to add",
      );
    };
    const count = await openAdd();
    // The next press of the button would only close the menu.
    await page.evaluate(`document.querySelector("[role=menu]:popover-open").hidePopover()`);
    for (let i = 0; i < count; i++) routes.push(i);
    for (const route of routes) {
      if (typeof route === "number") {
        await openAdd();
        await page.evaluate(`${ITEMS}[${route}].click()`);
      } else await page.evaluate(`location.hash = ${JSON.stringify(route)}`);
      const shown = await page
        .until(
          `(() => {
            const text = document.querySelector(".content")?.innerText ?? "";
            if (document.querySelector(".error-fallback")) return "error";
            return text.length > 60 && !text.includes("Wird geladen") && "shown";
          })()`,
          route,
          10_000,
        )
        .catch(() => "nothing");
      if (shown !== "shown") broken.push(`${typeof route === "number" ? await page.evaluate("location.hash") : route}: ${shown}`);
    }
    check(`all ${routes.length} pages open offline`, broken.length === 0, broken.join("; "));

    // Typed into a field that was entered with Tab or by a press: the number is
    // replaced, not added to.
    await page.evaluate(`location.hash = "/materials/${material}"`);
    const FIELDS = `[...document.querySelectorAll(".content input[inputmode=decimal]")].filter((f) => f.offsetParent)`;
    await page.until(`${FIELDS}.length > 3`, "the material's fields");
    const typed = [];
    for (const press of ["Tab", "touch"]) {
      if (press === "Tab") {
        await page.evaluate(`${FIELDS}[1].focus()`);
        for (const type of ["keyDown", "keyUp"]) await page.send("Input.dispatchKeyEvent", { type, key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 });
      } else {
        const at = await page.evaluate(`(() => { const f = ${FIELDS}[3]; f.scrollIntoView({ block: "center" }); const r = f.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2 }; })()`);
        await page.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [at] });
        await page.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
        await page.until(`document.activeElement === ${FIELDS}[3]`, "the field's focus");
      }
      const before = await page.until(`document.activeElement.matches("input[inputmode=decimal]") && document.activeElement.value`, "a number field");
      const digits = before.replace(/[^\d,].*$/, "").slice(0, 2);
      for (const text of digits) await page.send("Input.dispatchKeyEvent", { type: "char", text });
      typed.push([digits, await page.evaluate(`document.activeElement.value`)]);
      await page.evaluate(`document.activeElement.blur()`);
      await page.evaluate(`document.querySelector('[data-command="undo"], .topbar-history button')?.click()`);
    }
    check("what is typed replaces the number", typed.every(([a, b]) => a === b), typed.map(([a, b]) => `${a} → ${b}`).join(", "));

    // With the mouse: the press that enters the field marks all of it, the next
    // one sets the caret, and a part marked by dragging stays marked.
    const mouse = async (type, x, y) => page.send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
    const marked = `(() => { const f = document.activeElement; return [f.selectionStart, f.selectionEnd, f.value.length].join(); })()`;
    const spot = await page.evaluate(`(() => {
      const f = ${FIELDS}[1], r = f.getBoundingClientRect(), s = getComputedStyle(f), pen = document.createElement("canvas").getContext("2d");
      pen.font = s.font;
      return { x: r.x + parseFloat(s.paddingLeft) + parseFloat(s.borderLeftWidth), y: r.y + r.height / 2, digit: pen.measureText("0").width, length: f.value.length };
    })()`);
    const press = async (x) => { await mouse("mousePressed", x, spot.y); await mouse("mouseReleased", x, spot.y); return page.evaluate(marked); };
    const entered = await press(spot.x + 2 * spot.digit);
    await new Promise((resolve) => setTimeout(resolve, 600)); // no double click
    const [caret, caretEnd] = (await press(spot.x + 2 * spot.digit)).split(",");
    await new Promise((resolve) => setTimeout(resolve, 600));
    await mouse("mousePressed", spot.x + 1, spot.y);
    await mouse("mouseMoved", spot.x + 3 * spot.digit, spot.y);
    await mouse("mouseReleased", spot.x + 3 * spot.digit, spot.y);
    const [from, to, all] = (await page.evaluate(marked)).split(",").map(Number);
    check(
      "a press marks the number, a second one sets the caret, dragging marks a part",
      entered === `0,${spot.length},${spot.length}` && caret === caretEnd && to > from && to - from < all,
      `${entered}; ${caret},${caretEnd}; ${from},${to},${all}`,
    );

    // Safari's own undo takes the typing back in a field that was left, and the
    // focus with it. The event it asks with has to become the project's undo.
    const materials = `localStorage.getItem("elamx.materials")`;
    const untouched = await page.evaluate(materials);
    await page.evaluate(`${FIELDS}[1].select()`);
    await page.send("Input.dispatchKeyEvent", { type: "char", text: "7" });
    await page.until(`${materials} !== ${JSON.stringify(untouched)}`, "the typed number in the project");
    await page.evaluate(`document.activeElement.blur()`);
    const stopped = await page.evaluate(`!${FIELDS}[1].dispatchEvent(new InputEvent("beforeinput", { inputType: "historyUndo", bubbles: true, cancelable: true }))`);
    const back = await page.until(`${materials} === ${JSON.stringify(untouched)}`, "the number from before").catch(() => false);
    check("the browser's own undo is the project's in a field that was left", stopped && back === true);

    // A text that turns out to be no number changes nothing, although what was
    // typed on the way to it was calculated with.
    const project = `localStorage.getItem("elamx.materials")`;
    const [kept, value] = [await page.evaluate(project), await page.evaluate(`${FIELDS}[1].value`)];
    await page.evaluate(`${FIELDS}[1].focus()`);
    await page.send("Input.dispatchKeyEvent", { type: "char", text: "1" });
    const along = await page.until(`${project} !== ${JSON.stringify(kept)}`, "the first digit in the project");
    for (const text of ".000") await page.send("Input.dispatchKeyEvent", { type: "char", text });
    await page.until(`document.activeElement.getAttribute("aria-invalid") === "true"`, "a word about 1.000");
    const taken = (await page.evaluate(project)) === kept;
    await page.evaluate(`location.hash = "/settings/format"`);
    await page.until(`${FIELDS}.length === 0`, "another page");
    await page.evaluate(`location.hash = "/materials/${material}"`);
    await page.until(`${FIELDS}.length > 3`, "the material's fields");
    const shown = await page.evaluate(`${FIELDS}[1].value`);
    check("a refused number leaves the project as it was", along && taken && shown === value, `${value} → ${shown}`);

    // Both calculate with the modules' own core, which no page before needed.
    await page.evaluate(`location.hash = "/modules/draping"`);
    await page.until(`document.querySelector(".draping-pattern-size")`, "a draped shape");
    await page.evaluate(`location.hash = "/modules/sandwich"`);
    await page.until(`(() => { const b = document.querySelector(".sandwich-run > .btn-primary:not(:disabled)"); b?.click(); return !!b; })()`, "the sandwich's button");
    await page.until(`/\\d[.,]\\d/.test(document.querySelector(".sandwich-numbers")?.innerText ?? "")`, "a calculated sandwich", 60_000);
    check("draping and sandwich calculate offline", true);

    // A direct address: the page is in the part a server never sees.
    await page.goto(`${server.url}#/laminates/${laminate}/modules/buckling`);
    await page.until(`location.hash.endsWith("buckling")`);
    await page.reload();
    await page.until(`document.querySelector(".content")?.innerText.includes("λ")`, "buckling by its address");
    check("a page opens by its address", true);

    await page.evaluate(`localStorage.setItem("elamx.studentMode", "true"); location.hash = "/laminates/${laminate}/modules/clt"`);
    await page.reload();
    await page.until(RESULT, "a result");
    await page.evaluate(`[...document.querySelectorAll("button")].find((b) => b.textContent.trim() === "Rechenweg")?.click()`);
    await page.until(`document.querySelector(".katex .mord") && document.fonts.check("16px KaTeX_Main")`, "a formula");
    check("formulas are set offline", true);

    // The report brings the most of what is loaded late. The file is caught
    // where the browser would download it.
    await page.evaluate(`URL.createObjectURL = (blob) => { window.__pdf = blob.size; return "blob:none"; }; HTMLAnchorElement.prototype.click = () => {};
      document.querySelector(".topbar-menu").click()`);
    await page.until(`(() => { const b = [...document.querySelectorAll("button")].find((x) => /^Bericht erstellen/.test(x.textContent.trim())); b?.click(); return !!b; })()`, "the report's menu entry");
    await page.until(`(() => { const b = document.querySelector("dialog button[type=submit]"); b?.click(); return !!b; })()`, "the report's button");
    const pdf = await page.until("window.__pdf", "the report", 60_000);
    check("a report is made offline", pdf > 10_000, `${Math.round(pdf / 1000)} kB`);

    // --- a new version -----------------------------------------------------
    const next = path.join(work, "next");
    await build({
      root: WEB,
      logLevel: "error",
      define: { "import.meta.env.VITE_ELAMX_VERSION": JSON.stringify(NEXT) },
      build: { outDir: next, emptyOutDir: true },
    });
    // First a deployment caught half way: the new list, one old file.
    const half = path.join(work, "half");
    await cp(next, half, { recursive: true });
    await writeFile(path.join(half, "index.html"), await readFile(path.join(DIST, "index.html")));
    server = await serve({ root: half, base: BASE, port });
    const update = `navigator.serviceWorker.getRegistration().then((r) => r.update()).then(() => true, () => false)`;
    const other = await browser.page();
    await other.goto(server.url);
    await other.until(RESULT, "a result in a second window");
    await page.evaluate(update);
    await page.until(`navigator.serviceWorker.getRegistration().then((r) => !r.installing)`, "the half deployment's end", 60_000);
    check(
      "a half finished deployment is not taken",
      await page.evaluate(`navigator.serviceWorker.getRegistration().then((r) => !r.waiting && !document.querySelector(".app-notice"))`),
    );

    server.setRoot(next);
    await page.evaluate(`localStorage.setItem("elamx.studentMode", "false"); location.hash = "/laminates/${laminate}"`);
    await page.evaluate(update);
    await page.until(`document.querySelector(".app-notice")`, "the offer of the new version", 60_000);
    check("a new version is offered", true, await page.evaluate(`document.querySelector(".app-notice p").innerText`));
    check("and waits: the page still runs on the old one", (await openAbout(page)).includes(version));
    await page.evaluate(`document.querySelector(".about-dialog").close()`);
    await other.reload();
    await other.until(RESULT, "a result");
    check("as does one that is loaded now", (await openAbout(other)).includes(version));

    // Typed, not confirmed, and then the switch.
    const NOTATION = `document.querySelector('input[placeholder="[0/±45/90]s"]')`;
    await page.until(`(() => { ${NOTATION}?.focus(); ${NOTATION}?.select(); return document.activeElement === ${NOTATION}; })()`, "the layup's field");
    await page.send("Input.insertText", { text: "[0/33/90]s" });
    await page.evaluate(`window.__before = true; document.querySelector(".app-notice .btn-primary").click()`);
    await page.until(`!window.__before && document.querySelector(".topbar-menu")`, "the reload");
    check("the switch brings the new version", (await openAbout(page)).includes(NEXT));
    check("and keeps what was being typed", (await page.until(`${NOTATION}?.value`, "the layup")) === "[0/33/90]s");

    await other.until(`document.querySelector(".app-notice")`, "the hint in the other window");
    await other.evaluate(`document.querySelector(".about-dialog").close(); location.hash = "/laminates/${laminate}/modules/springIn"`);
    await other.until(`(document.querySelector(".content")?.innerText.length ?? 0) > 200 && !document.querySelector(".error-fallback")`, "a page of the old version");
    check("the other window goes on with the old version, and says so", true);

    await other.goto("about:blank");
    await page.reload();
    await page.until(`caches.keys().then((names) => names.filter((n) => n.startsWith("elamx:")).length === 1)`, "the old version's removal", 30_000);
    check("the old version is removed when no window needs it", true);

    // --- who was asked -----------------------------------------------------
    const foreign = [...page.requests, ...other.requests].filter((url) => !/^(data|blob|about):/.test(url) && !url.startsWith(new URL(server.url).origin));
    check("no other server was ever asked", foreign.length === 0, foreign.join(" "));
    const problems = [...page.problems, ...other.problems].filter((text) => !/ERR_CONNECTION_REFUSED|sw\.js|Failed to fetch/.test(text));
    check("no error was reported", problems.length === 0, problems.join("\n"));
  } finally {
    await browser.close();
    await server.close().catch(() => {});
    await rm(work, { recursive: true, force: true });
  }
}

await main().catch((error) => {
  console.error(error);
  failed++;
});
process.exit(failed ? 1 : 0);
