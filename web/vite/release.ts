import { createHash } from "node:crypto";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

const WEB = fileURLToPath(new URL("../", import.meta.url));
const read = (file: string) => readFileSync(path.join(WEB, file), "utf8");

/**
 * What turns a build into something that can be put on a server: the service
 * worker with the list of what belongs together, and the licences.
 *
 * It runs over the finished folder, so that the list is what is really there.
 */
export function release(): Plugin {
  const packages = new Set<string>();
  return {
    name: "elamx-release",
    apply: "build",
    enforce: "post",

    // Everything a first result needs, named here so that it comes side by
    // side: the app is asked for only once there is a language (see
    // src/main.tsx), and the core only once there is an app.
    transformIndexHtml: {
      order: "post",
      handler(_html, { bundle }) {
        const named = (pattern: RegExp) => {
          const file = Object.keys(bundle ?? {}).find((name) => pattern.test(name));
          if (!file) throw new Error(`the build holds no ${pattern}`);
          return `./${file}`;
        };
        return [
          { tag: "meta", attrs: { name: "elamx-release", content: "%RELEASE%" }, injectTo: "head" },
          { tag: "link", attrs: { rel: "modulepreload", crossorigin: true, href: named(/\/start-[^/]*\.js$/) }, injectTo: "head" },
          { tag: "link", attrs: { rel: "stylesheet", crossorigin: true, href: named(/\/start-[^/]*\.css$/) }, injectTo: "head" },
          {
            tag: "link",
            attrs: { rel: "preload", as: "fetch", crossorigin: true, fetchpriority: "low", href: named(/\/core-start-[^/]*\.bin$/) },
            injectTo: "head",
          },
        ];
      },
    },

    generateBundle(_options, bundle) {
      for (const output of Object.values(bundle)) {
        if (output.type !== "chunk") continue;
        for (const id of Object.keys(output.modules)) {
          const found = /^.*[\\/]node_modules[\\/]((?:@[^\\/]+[\\/])?[^\\/]+)[\\/]/.exec(id.replace(/^\0/, ""));
          if (found && !found[1].startsWith(".")) packages.add(path.resolve(WEB, found[0]));
        }
      }
    },

    writeBundle({ dir }) {
      if (!dir) throw new Error("no output folder");
      writeFileSync(path.join(dir, "LICENSE.txt"), read("../LICENSE"));
      writeFileSync(path.join(dir, "THIRD-PARTY-LICENSES.txt"), notices([...packages]));

      const digest = (content: Buffer | string) => createHash("sha256").update(content).digest("base64");
      const files: Record<string, string> = {};
      for (const name of (readdirSync(dir, { recursive: true, encoding: "utf8" }) as string[]).sort()) {
        const file = path.join(dir, name);
        const url = name.replaceAll("\\", "/");
        if (statSync(file).isDirectory() || url === "sw.js" || url === "index.html") continue;
        files[url] = digest(readFileSync(file));
      }
      const page = path.join(dir, "index.html");
      const html = readFileSync(page, "utf8");
      const id = digest(JSON.stringify(files) + html).replace(/\W/g, "").slice(0, 16);
      const stamped = html.replace("%RELEASE%", id);
      if (stamped === html) throw new Error("index.html has no place for the release");
      writeFileSync(page, stamped);
      files["index.html"] = digest(stamped);

      const worker = read("sw/sw.js").replace('"%RELEASE%"', JSON.stringify(id)).replace('"%FILES%"', JSON.stringify(files, null, 1));
      if (worker.includes("%")) throw new Error("the service worker was not filled in");
      writeFileSync(path.join(dir, "sw.js"), worker);
    },
  };
}

/** The licence of everything that is in the program and not ours. */
function notices(folders: string[]): string {
  const parts = folders.map((folder) => {
    const { name, version, license, repository } = JSON.parse(readFileSync(path.join(folder, "package.json"), "utf8"));
    const texts = readdirSync(folder)
      .filter((file) => /^(licen[cs]e|notice|copying)/i.test(file))
      .map((file) => readFileSync(path.join(folder, file), "utf8").trim());
    const source = typeof repository === "string" ? repository : repository?.url;
    if (!license && texts.length === 0) throw new Error(`${name} states no licence`);
    return { name: name as string, text: `${name} ${version} - ${license}\n${source ?? ""}\n\n${texts.join("\n\n")}` };
  });
  parts.sort((a, b) => a.name.localeCompare(b.name));
  const line = `\n\n${"-".repeat(78)}\n\n`;
  return [read("vite/third-party.txt").trim(), ...parts.map((p) => p.text.trim())].join(line) + "\n";
}

/** KaTeX names every font three times. Every browser this app runs in reads
 *  the first, and the other two would only be stored for offline use. */
export function onlyWoff2(): Plugin {
  return {
    name: "elamx-only-woff2",
    enforce: "pre",
    transform(code, id) {
      if (!/katex(\.min)?\.css$/.test(id)) return null;
      return { code: code.replace(/,\s*url\([^)]*\.(woff|ttf)\)\s*format\("(woff|truetype)"\)/g, ""), map: null };
    },
  };
}
