# eLamX Web

A from-scratch web reimplementation of [eLamX](https://www.tu-dresden.de/ing/maschinenwesen/ilr/lft/elamx), the classical laminate theory (CLT) calculation tool for fiber-reinforced composites. The calculation core is ported from the original Java desktop application to Rust and compiled to WebAssembly; the UI is a new React/TypeScript frontend.

![A rectangular plate of a 16-ply laminate under transverse load, coloured by the stress along the fibres, with its supports, its load and the colour bar](docs/images/plate-3d.png)

## What it does

A laminate is a stack of plies, each with its own material, thickness and fibre
angle — and most of what an engineer wants to know about one follows from that
stack: how stiff it is, what each ply carries, whether it fails, how far a plate
of it bends, and at what load it buckles. eLamX Web does that arithmetic and
then draws the answer.

- **Analyses per laminate** — layer-by-layer CLT with the ABD matrix and a
  failure check per ply, last-ply failure with the failure sequence from the
  first ply to the last, the laminate failure body with the current load as a
  point on it, plate buckling, deflection and free vibration (with
  stiffeners), spring-in of a cured corner, the stress field around a cutout,
  thin-walled pressure vessels, and material cards for Nastran, Abaqus, ANSYS
  and LS-DYNA.
- **Per material and per project** — micromechanics from fibre and matrix, the
  carpet plot, the 3D failure body of any of 26 criteria (24 for composites,
  von Mises and Tresca for metals) drawn to scale, a stacking-sequence search
  with the other analyses as constraints, a comparison of laminates and load
  cases side by side, and studies: a criteria matrix and parameter sweeps.
- **Work with the results** — undo across the whole project, a layup pasted
  from Excel or typed as `[0/±45/90]2s`, several failure criteria per ply with
  the governing one named, RF, inverse RF or margin of safety, every table to
  Excel or CSV, every chart as PNG, SVG or CSV, and a PDF report with the
  derivations in it.
- **A plate you can actually look at** — the deflected laminate as a solid with
  its real thickness and its plies visible at the cut edge, coloured by any of
  eight result quantities, in any ply, at any face of it. The supports and the
  loads are drawn where they act, the extremes are marked, and pointing at the
  plate reads off the value.
- **It answers to the original** — the calculation core is checked against
  numbers produced by eLamX 3.x itself, and those numbers are in the repository.
  Projects stay `.elamx` files that eLamX 3.x opens: what only the web version
  knows sits in a `<webExtension>` element the original reads past.

Nothing leaves the machine it is opened on: the core is WebAssembly, there is
no server and no account. The same build runs in a browser tab and, wrapped in
[a desktop program](#a-desktop-program), on Windows, Linux and macOS —
**[ready-built installers are on the releases page](https://github.com/AndiMb/eLamX/releases/latest)**,
unsigned, so your system will ask whether you meant it.

| | |
| --- | --- |
| ![The stacking editor: sixteen plies with their angles, thicknesses and materials, beside a preview of the stack](docs/images/laminate.png) | ![The first buckling mode of a plate under uniaxial compression, with the load arrows on its edges](docs/images/buckling.png) |
| The stack, edited where it is read. | The first buckling mode, and the load that causes it. |

The interface is German and English; the screenshots show German. It works on
a phone as well as on a desktop: below 640 px the laminate tree becomes a tab
bar, tables become cards and the heavier panels fold away.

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
cd ../wasm-modules
wasm-pack build --target web --profile modules --out-dir ../../web/src/modules-pkg
```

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

## Languages

The UI ships in English and German, switchable at runtime via the picker in the
top bar (the choice is remembered in `localStorage`; on first visit the browser's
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
`CATALOGS`, and add an entry to `LOCALES`. TypeScript then lists every key you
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
the port against numbers the original Java eLamX 3.x produced. Those numbers are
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

GPL-3.0-only, matching the original eLamX project.
