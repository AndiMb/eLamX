// The service worker: keeps one complete version of eLamX in the browser and
// starts from it, with a network or without.
//
// vite/release.ts fills in which version this is and what belongs to it. Three
// rules follow from that list:
//
// - All or nothing. Every file is checked against the digest it had when it
//   was built, and one that is missing or different - because the server got a
//   new version in between - stops the whole installation. The program and the
//   core it calculates with can therefore never come from two versions.
// - No version replaces another by itself. A new one is stored and then waits
//   until the reader accepts it (or has closed every window).
// - A window goes on with what it started with. Files carry their content in
//   their name, so what an older window still asks for is found in the older
//   store, which is kept until that window is gone.
const RELEASE = "%RELEASE%";
const FILES = "%FILES%";

const SCOPE = new URL(self.registration.scope);
// One server can hold several apps, and they share these names.
const OURS = `elamx:${SCOPE.pathname}:`;
const CACHE = OURS + RELEASE;
const PARALLEL = 4;

const urlOf = (file) => new URL(file, SCOPE).href;

async function digest(bytes) {
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return btoa(String.fromCharCode(...hash));
}

const ourCaches = async () => (await caches.keys()).filter((name) => name.startsWith(OURS));

/** The file as it was built: from an older store where it has not changed,
 *  else from the server. */
async function obtain(file) {
  const attempts = [
    async () => {
      for (const name of await ourCaches()) {
        const kept = await (await caches.open(name)).match(urlOf(file));
        if (kept) return kept;
      }
      return null;
    },
    () => fetch(urlOf(file), { cache: file.startsWith("assets/") ? "default" : "no-cache" }),
    () => fetch(urlOf(file), { cache: "reload" }),
  ];
  let found = "not found";
  for (const attempt of attempts) {
    const response = await attempt();
    if (!response) continue;
    if (!response.ok) {
      found = `${response.status}`;
      continue;
    }
    const bytes = await response.arrayBuffer();
    if ((await digest(bytes)) === FILES[file]) {
      const type = response.headers.get("Content-Type");
      // Made anew: a redirected or compressed answer brings headers that are
      // wrong for what is stored.
      return new Response(bytes, { headers: type ? { "Content-Type": type } : {} });
    }
    found = "another version";
  }
  throw new Error(`${file}: ${found}`);
}

async function storeAll() {
  const cache = await caches.open(CACHE);
  const waiting = Object.keys(FILES);
  const work = async () => {
    for (let file = waiting.shift(); file; file = waiting.shift()) {
      // There already when an earlier attempt was cut off.
      if (!(await cache.match(urlOf(file)))) await cache.put(urlOf(file), await obtain(file));
    }
  };
  await Promise.all(Array.from({ length: PARALLEL }, work));
}

self.addEventListener("install", (event) => event.waitUntil(storeAll()));

// Claimed at once, so that a first visit is safe from here on and not only
// from the next one.
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

async function answer(file, request) {
  const cache = await caches.open(CACHE);
  const stored = await cache.match(urlOf(file));
  if (stored) return stored;
  if (file.startsWith("assets/")) {
    for (const name of await ourCaches()) {
      const older = await (await caches.open(name)).match(urlOf(file));
      if (older) return older;
    }
  }
  return fetch(request);
}

self.addEventListener("fetch", (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== SCOPE.origin || !url.pathname.startsWith(SCOPE.pathname)) return;
  const file = decodeURIComponent(url.pathname.slice(SCOPE.pathname.length)) || "index.html";
  // Anything else is not ours to answer.
  if (Object.hasOwn(FILES, file) || file.startsWith("assets/")) event.respondWith(answer(file, request));
});

async function dropOlder(sender) {
  const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
  const here = windows.filter((client) => client.url.startsWith(SCOPE.href));
  // Another window may still run on what would be deleted. Not a matter of
  // their number: a sender that reloads is missing from the list.
  if (here.some((client) => client.id !== sender.id) || self.registration.waiting || self.registration.installing) return;
  for (const name of await ourCaches()) if (name !== CACHE) await caches.delete(name);
}

self.addEventListener("message", (event) => {
  if (event.data === "release") event.ports[0]?.postMessage(RELEASE);
  else if (event.data === "take over") event.waitUntil(self.skipWaiting());
  else if (event.data === "started") event.waitUntil(dropOlder(event.source));
});
