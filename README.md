# eLamX Web

A from-scratch web reimplementation of [eLamX²](https://github.com/AndiMb/eLamX2), the classical laminate theory (CLT) calculation tool for fiber-reinforced composites. The calculation core is ported from the Java desktop program to Rust and compiled to WebAssembly; the UI is a new React/TypeScript frontend. Version 0.5.0 calculates as eLamX² 3.4.0 does and shares its project files ([more on both](#elamx-web-and-elamx)).

![A rectangular plate of an eight-ply laminate under transverse load, coloured by the stress along the fibres, with its supports, its load and the colour bar](docs/images/plate-3d.png)

## What it does

A laminate is a stack of plies, each with its own material, thickness and fibre
angle — and most of what an engineer wants to know about one follows from that
stack: how stiff it is, what each ply carries, whether it fails, how far a plate
of it bends, and at what load it buckles. eLamX Web does that arithmetic and
then draws the answer.

- **Analyses per laminate** — layer-by-layer CLT with the ABD matrix and a
  failure check per ply, shear between the plies from transverse forces,
  last-ply failure with the failure sequence from the first ply to the last,
  the laminate failure body with the current load as a point on it, plate
  buckling, deflection and free vibration (with stiffeners), the stress field
  around a cutout and the notched strength of a circular hole, spring-in of a
  cured corner and its unfolding under a moment, pressure vessels and tubes
  under combined loads with buckling, and material cards for Nastran, Abaqus,
  ANSYS and LS-DYNA.
- **Joints and beams** — bolted joints, bonded lap joints, and beam sections
  made of laminates, which can serve as stiffeners of a plate.
- **Per material and per project** — a database of 56 materials with the source
  of their values, micromechanics from fibre and matrix, the carpet plot, the
  3D failure body of any of 26 criteria (24 for composites, von Mises and
  Tresca for metals) drawn to scale, sandwich panels with finite elements,
  draping of a ply over eleven bodies, a stacking-sequence search with the
  other analyses as constraints, a comparison of laminates and load cases side
  by side, studies (a criteria matrix and parameter sweeps), and the evaluation
  of test series.
- **Work with the results** — undo across the whole project, a layup pasted
  from Excel or typed as `[0/±45/90]2s`, several failure criteria per ply, each
  with its own load level and the governing one named, RF, inverse RF or margin of safety, every table to
  Excel or CSV, the raw data of a calculation as CSV or JSON, every chart as PNG, SVG or CSV, and a PDF report with the
  derivations in it.
- **A plate you can actually look at** — the deflected laminate as a solid with
  its real thickness and its plies visible at the cut edge, coloured by any of
  eight result quantities, in any ply, at any face of it. The supports and the
  loads are drawn where they act, the extremes are marked, and pointing at the
  plate reads off the value.
- **It answers to the original** — the calculation core is checked against
  numbers produced by eLamX² itself, and those numbers are in the repository.

Nothing leaves the machine it is opened on: the core is WebAssembly, there is
no server and no account. The same build runs in a browser tab and, wrapped in
[a desktop program](#a-desktop-program), on Windows, Linux and macOS —
**[ready-built installers are on the releases page](https://github.com/AndiMb/eLamX/releases/latest)**,
unsigned, so your system will ask whether you meant it.

| | |
| --- | --- |
| ![The stacking editor: the plies of a symmetric laminate with their angles, thicknesses and materials, beside a preview of the stack](docs/images/laminate.png) | ![The first buckling mode of a plate under uniaxial compression, with the load arrows on its edges](docs/images/buckling.png) |
| The stack, edited where it is read. | The first buckling mode, and the load that causes it. |

The interface is German and English; the screenshots show German. It works on
a phone as well as on a desktop: below 640 px the laminate tree becomes a tab
bar, tables become cards and the heavier panels fold away.

<!-- WEB ADDRESS: take this comment away once the page is online, and check the
     address first.
**Try it in the browser: [andimb.github.io/eLamX](https://andimb.github.io/eLamX/)** —
nothing to install, and after the first visit it works without a network.
-->

## eLamX Web and eLamX²

[eLamX² 3.4.0](https://github.com/AndiMb/eLamX2/releases/latest) is the desktop
program in Java, with a [wiki](https://github.com/AndiMb/eLamX2/wiki) on the
theory, the limits and an example for each calculation, which holds for both
programs.

| | eLamX Web | eLamX² |
| --- | --- | --- |
| Runs | in a browser, on a phone too, or as a desktop program without Java | as a Java program |
| Calculations | those of eLamX² 3.4.0; besides, the comparison, studies, a PDF report and saved drapings | the same; besides, the batch mode with text and HDF5 output |
| Projects | `.elamx`, kept in the browser until you save them | `.elamx` files |

**Projects go both ways.** Each program opens what the other has saved and
keeps the inputs it does not use itself. What only the web version knows -
studies, drapings, more than two criteria of a ply - sits in a
`<webExtension>` element that eLamX² carries along.

- A project with inputs that are new in eLamX² 3.4 - a second criterion or a
  load level, transverse forces, joints, sections, tubes with more loads - is
  saved as file version 2. eLamX² 3.1 to 3.3 refuse it, because they would
  leave those inputs out of the result. The app says so at the first save.
- **eLamX Web 0.4.0 does open such files, without a word, and calculates without
  those inputs.** When it saves, it deletes the second criterion, load levels,
  transverse forces and the inputs of notched strength and corner unfolding.
  Please update it wherever such projects are edited.

## Structure

- **`elamx-core/`** — Rust workspace.
  - `core/` — the CLT calculation engine itself (materials, layers, laminates, ABD-matrix assembly, failure criteria (twenty-four for composites plus Tresca and von Mises for a metal ply) and their 3D failure envelopes, reserve factors, last-ply-failure, pressure vessels, `micromechanics/` for predicting a ply's stiffness from its fibre and matrix, `spring_in/` for the residual angle a cured corner keeps, `cutout/` for the closed-form stress field around a hole, and `optimization/` for searching out a stacking sequence with the other modules as constraints), plus `plate/` for rectangular-plate analyses on top of a laminate (buckling, deformation and free vibration, sharing the Ritz machinery in `plate/ritz.rs` and the beam stiffeners in `plate/stiffener.rs`), `draping/` for how a ply lies on a curved body, and `sandwich/` for the checks of a sandwich panel.
  - `sandwich-kernel/` — the finite elements behind `sandwich/`, with a solver of its own that needs one thread and little memory.
  - `wasm/` — thin `wasm-bindgen` bindings exposing `core` to the browser (JSON in, JSON out).
  - `wasm-modules/` — the same for draping and sandwich panels, as a second module that is loaded when one of them is first used. `node bench/node.mjs` times it.
- **`web/`** — React + TypeScript + Vite frontend. State is managed with Jotai (one reactive atom family per laminate/material), all calculations run client-side via the WASM module. `scripts/generate-material-catalog.mjs` extracts eLamX's bundled material database from the Java source into `src/lib/materialCatalog.ts`; both are committed.
- **`desktop/`** — an Electron shell that packages the built frontend as a desktop program for Windows, Linux and macOS. It adds nothing to the app: the same bundle runs in a browser tab, and the shell only supplies what a page cannot have — a real Open dialog, a Save that writes back to the file it opened, and a file association for `.elamx`.

## Getting started

### Prerequisites

- [Rust](https://rustup.rs/) (stable) + [`wasm-pack`](https://github.com/wasm-bindgen/wasm-pack) 0.15 (what CI builds with)
- [Node.js](https://nodejs.org/) 22 (what CI uses; Vite 8 needs 20.19 at the least)

### Build the WASM core

```sh
cd elamx-core/wasm
wasm-pack build --target web --out-dir ../../web/src/wasm-pkg
wasm-pack build --target web --profile start --out-dir ../../web/src/wasm-pkg/start -- --no-default-features
cd ../wasm-modules
wasm-pack build --target web --profile modules --out-dir ../../web/src/modules-pkg
```

The second is the same core with the strength calculation only. The browser starts with it, built for size and a sixth of the whole, and loads the whole core after the first result. The third holds the sandwich and draping calculations, fetched when one of them is opened.

This regenerates `web/src/wasm-pkg/` and `web/src/modules-pkg/`, which are gitignored and must be rebuilt after any change under `elamx-core/`.

### Run the frontend

```sh
cd web
npm install
npm run dev
```

Other useful commands (run from `web/`): `npm run build` (typecheck + production build), `npm run lint` (Oxlint), `npm test` (Vitest).

The frontend suite covers the parts that are arithmetic or state rather than
pixels: stacking notation, number formatting, unit round-trips, the store's
migrations, the comparison's bookkeeping, the project file's round trip and
the report's structure. It runs in Node with a small
`localStorage` stand-in (`src/test/setup.ts`) rather than a DOM - what needs a
real browser is checked in one, where a jsdom stub would prove nothing.

## A desktop program

The frontend is a static bundle and runs in any browser, `web/dist/` on a web
server included. `desktop/` wraps that same bundle in Electron for the case
where a program is wanted rather than a page — on Windows, Linux and macOS.

```sh
cd desktop
npm install
npm start          # build the frontend, then run it in the shell
npm run dist       # Windows: installer + portable, into release/
npm run dist:linux # AppImage + deb
npm run dist:mac   # dmg + zip, x64 and arm64
npm run smoke      # start the packaged app and check it works
```

Each platform's build goes to `desktop/release/`. They are all around 110 MB,
because Electron brings its own Chromium — that is the price of not depending
on what is installed on the machine. A platform can only be built on itself;
for all three at once, use the workflow below.

`npm run smoke` is the check that packaging cannot make for itself. Packaging
can succeed and still ship a stale bundle, a worker that will not start or a
wasm module served as the wrong type — none of which produce an error at build
time, only a window that opens and does nothing. So it starts the packaged
binary, asks it whether it is where it should be, whether the page can reach
Node (it must not), and whether a plate calculation comes back.

Two details are worth knowing before changing anything there:

- **The app is served over a custom `app://` scheme, not from `file://`.** The
  calculation core runs in a *module* worker, and Chromium refuses module
  scripts over `file://`; the WASM module also wants a real `application/wasm`
  Content-Type, which `file://` does not provide. The scheme is registered as
  standard and secure, which additionally gives the renderer a stable origin,
  so the `localStorage` the whole project state lives in survives.
- **The renderer stays a web page.** No Node integration, an isolated context,
  and a preload that exposes four named functions and nothing else. Everything
  else in the app is unchanged web code and asks the shell for nothing — see
  `web/src/lib/desktop.ts`, which returns `null` in a browser and is what every
  call site checks.

The executables are **not code-signed**, so Windows SmartScreen and macOS
Gatekeeper will warn about them on another machine. That needs a certificate,
not a change here.

## On a web server

`npm run build` leaves the complete web version in `web/dist/`: static files
with relative addresses, for the root of a server or any path below it. There
is nothing to install on the server and nothing to configure in the app.

| Way | For | Remarks |
| --- | --- | --- |
| GitHub Pages | everyone, and phones in particular | free, https, compresses; no response headers of one's own; GitHub logs visitors' IP addresses |
| ZIP on a server of one's own | universities and companies, also without internet access | any static server; headers and logs are yours |
| [Desktop program](#a-desktop-program) | work without a browser, files opened by double click | around 110 MB per platform |

**The ZIP.** Unpack `elamx-web-<version>.zip` (the workflow "Web release" makes
it) into the server's web folder and open the address, e.g.
`https://server.example/eLamX/`. Two things matter:

- **https.** Browsers allow use without a network, installing as an app and
  protected storage only there (and on `localhost`). Over plain http eLamX
  calculates all the same, but only with the server at hand.
- **Not as a file.** Opened from a folder (`file://`) browsers refuse its
  modules. `node web/scripts/serve.mjs` or `python -m http.server` will do for
  a try.

An update replaces the whole folder. Whoever has eLamX open keeps the old
version until they accept the new one; a half finished upload is recognised
and not used.

Pages are addressed behind a `#` (`…/eLamX/#/laminates/…`), a part of the
address no server sees, so direct links need no rewrite rule.

**Headers.** The content security policy is in the page itself. Two things can
only be sent by the server, and are worth it where that is possible:

```nginx
location /eLamX/ {
    add_header X-Content-Type-Options nosniff;
    add_header Content-Security-Policy "frame-ancestors 'none'";
    add_header Cache-Control no-cache;     # ask before using an old copy
    gzip on;
    gzip_types text/css text/javascript application/javascript application/json image/svg+xml;
}
```

```apache
<Directory "/var/www/html/eLamX">
    Header set X-Content-Type-Options nosniff
    Header set Content-Security-Policy "frame-ancestors 'none'"
    Header set Cache-Control no-cache
    AddOutputFilterByType DEFLATE text/html text/css text/javascript application/javascript application/json image/svg+xml
</Directory>
```

Compression is the one that is felt: over 1.6 Mbit/s with a slowed-down
processor the first result takes 4.6 s with it and 7.6 s without. The
calculation core is packed already and needs none.

**GitHub Pages.** The workflow "Web release" publishes only when it is started
by hand with "publish" ticked, on `main`, and after Pages has been switched on
(Settings → Pages → Source: GitHub Actions).

### Without a network

After the first visit a service worker has stored the whole program, about
10 MB, and eLamX starts and calculates without a network - every page, the
formulas and the report included. A new version is loaded in the background,
checked file by file against the digests of its build, and offered; it takes
over when you say so. The menu's last entry names the version and the state.
The desktop program needs none of this and does not use it.

### Your data

- **All calculations run on your device.** eLamX sends no project data, sets no
  cookies, counts nothing and calls no server but the one it came from.
  `npm run check:web` records every request the app makes and fails on any
  other; the content security policy forbids them as well. What the server's
  operator logs of an ordinary page view is up to them - GitHub states that it
  [stores visitors' IP addresses](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages).
- **The project is kept in this browser only, and a browser may delete it.**
  Save what matters as an `.elamx` file.
  - Safari, and every browser on an iPhone or iPad, deletes a site's data after
    [seven days of use without a visit](https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/)
    to it. An app on the home screen is exempt; it has a storage of its own.
  - Every browser may [delete it when space runs out](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria),
    unless it has granted protected storage. eLamX asks for that after your
    first change (in Firefox, which puts the question to you, by a button in
    the window behind the menu's last entry).
  - Private windows and "delete browser data" remove it in any case.

`npm run check:web` (after `npm run build`) checks all of this from a plain
server under `/eLamX/` with the Chrome or Edge on the machine. It also holds the
start to a size: a page that is not needed for the first result belongs in a
file of its own, by `lazyPage()`.

## Languages

The UI ships in English and German, switchable at runtime in the menu at the top
right (the choice is remembered in `localStorage`; on first visit the browser's
`navigator.languages` decides, falling back to English).

Translations live in `web/src/i18n/`:

- `en.ts` — the English catalog. It is the **source of truth**: `MessageKey` is
  derived from its keys, so every other catalog is typed as
  `Record<MessageKey, string>` and a missing or misspelled key is a compile
  error, not a runtime hole. (English holds this role because the original Java
  eLamX did the same — NetBeans `Bundle.properties` is English, with
  `Bundle_de.properties` as the German overlay.)
- `de.ts` — the German catalog.
- `index.tsx` — the runtime: `useT()` in components, `t()` for non-React call
  sites, `useTx()` when a placeholder is a React node, plus
  `failureModeLabel()` for the failure-mode identifiers coming out of the Rust
  core (which stay language-neutral on that side).

To add a language, create `xx.ts` typed as `Messages`, register it in
`LOADERS`, and add an entry to `LOCALES`. TypeScript then lists every key you
still have to translate.

Note that numbers are formatted per locale (`1,234.5` vs `1.234,5`); parsing
accepts both decimal separators regardless of language.

### Regenerate the TypeScript bindings

The types that cross the wasm boundary are not written twice. `web/src/lib/generated/`
is produced from the Rust structs by [ts-rs](https://github.com/Aleph-Alpha/ts-rs)
and committed, so the frontend builds without a Rust toolchain:

```sh
cd elamx-core
cargo test --workspace --features ts
```

Run this after changing any type that a `compute_*` entry point takes or returns,
and commit what changes. `web/src/lib/types.ts` gives those types the app's own
names (`Dto` for a payload, `Id` for a string union) and holds what only the
frontend has - the criterion catalog, the unit tables, the defaults. CI
regenerates and fails on any difference.

### Run the Rust tests

```sh
cd elamx-core
cargo test
```

This includes the golden-master suite in `core/tests/golden/`, which compares
the port against numbers the original Java eLamX² produced. Those numbers are
checked in, so the suite needs no Java installation - see
`core/tests/golden/README.md` for how to regenerate them when the cases change.

It comes in two halves. `golden_master.rs` drives the reference cases from a
JSON twin of the inputs, so the Java run and the Rust one cannot drift apart on
what they were asked. `batch_crosscheck.rs` hands both programs the *same*
`.elamx` file - the port reads it with `project::read_elamx` - and compares
what each made of it, which is the half that can fail on the reader rather than
the arithmetic.

## Continuous integration

`.github/workflows/ci.yml` runs the Rust suite, the `wasm-pack` build and the
frontend's lint, tests and typecheck/build on every push to `main` and on every
pull request - the same commands documented above.

`.github/workflows/desktop.yml` builds the desktop applications for Windows,
Linux and macOS. It runs on demand and on a version tag rather than on every
push: each run produces over 100 MB per platform. The WASM core is built once
and handed to the three packaging jobs, since `wasm32-unknown-unknown` output
does not depend on what compiled it.

The Windows and Linux artifacts are smoke-tested there (Linux under `xvfb`);
the macOS one is build-verified only, because starting a windowed application
on a hosted macOS runner needs a login session that is not reliably present,
and a failure for that reason would say nothing about the build.

`.github/workflows/web.yml` makes the ZIP for [a web server](#on-a-web-server)
and, only if asked to in the same form, publishes it to GitHub Pages. It never
runs by itself.

`.github/dependabot.yml` opens the dependency updates as pull requests, grouped
by ecosystem so a week's patches arrive as one reviewable change per project
rather than a dozen. Majors are deliberately left out of those groups: a major
is a decision - TypeScript 7 replaced the compiler, an Electron major moves
Chromium under the application - and wants a build to look at.

Nothing is code-signed. That is a decision rather than an oversight — it costs
a certificate per platform and, on macOS, notarisation on top — so the
artifacts are fine to hand to a colleague and will be warned about by
SmartScreen and Gatekeeper on a stranger's machine.

## License

GPL-3.0-only, matching the original eLamX project; the text is in
[LICENSE](LICENSE). The licences of the components are in every build as
`THIRD-PARTY-LICENSES.txt`: those of the npm packages are collected when it is
made, those of the core's crates and the report's fonts are kept in
`web/vite/third-party.txt` and want a look when `elamx-core/Cargo.lock` changes.
