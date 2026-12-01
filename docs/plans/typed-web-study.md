# Typed web generation study

## Decision

The programme should be staged: Stage 1 converts every editable browser, worker and Node script to handwritten pedantic TypeScript kept as a Minijinja template, makes compiler-derived Rust boundary declarations mandatory inputs, renders only into build staging and ships only successful `tsc` output; Stage 2 moves behavior into Rust surface by surface where ownership and measured cost justify it.

Stage 1 delivers the required compile-time guarantee because the registration derive, generated catalog and host-book models, loader shapes and wasm-bindgen declarations are the only boundary types the handwritten logic may import; where the behavior is written does not determine whether a Rust variant addition makes `tsc` fail.

Stage 2 should start with surfaces that speak a protocol or own state transitions, validation or duplicated state, while DOM-only presentation moves last or never; deferring those rewrites avoids paying wasm-size, startup and browser-API costs merely to relocate behavior that Stage 1 already checks against the Rust-owned boundary.

Published game bundles remain retained artifacts. Their on-ice page scripts may receive only declared, mechanically checked care edits whose game observations remain unchanged; new behavior lives in typed generated source. The historical JavaScript surrounding a declared import and initializer edit remains under the historical-artifact exception and need not be retyped.

The first implementation lane is complete: `web/hosts.js`, `web/loader.js`, `deploy/check-hosts.mjs` and all three of their Node suites became legacy TypeScript templates. This is the smallest surface that crosses Rust loader enums, hand-built `JsValue` event objects, wasm-bindgen glue, `games.json`, `server.json`, a browser module, a Node consumer and the Pages deploy gate.

A Fire-first lane would prove one protocol union with fewer page lines, but it would not prove the shared catalog, host book, browser-and-Node module split or deploy gate; hosts plus loader is the smaller credible proof of the whole architecture rather than only its enum renderer.

Landing the loader lane's 528 handwritten JavaScript lines is acceptable only as the integration prerequisite for this first conversion lane: they are migration input, not accepted Stage 1 source, and no later page lane should add another naked JavaScript surface.

## Measured inventory

The stated 128-file, 28,203-line baseline does not describe one tree: `develop` at `0cc4387b` contains 127 tracked `.js`, `.mjs` and `.cjs` files outside every `/pkg/` directory and they total exactly 28,203 newline characters, while fetched `sokol/lane/loader` at `d19f70c9` adds `web/loader.js` and its independent suite. The earlier post-loader figure counted the module but omitted `web/loader.test.mjs`; the phase 1 row below therefore uses a fresh six-file measurement at its actual base rather than extending that incomplete inventory.

The line measure is `wc -l`, which reproduces the 28,203-line baseline; `web/games/fire/v1/index.html` lacks a final newline, so its reported 78 is one below its logical line count.

### Tracked script files on develop

|Role|Exhaustive paths or path classes|Files|Lines|
|----|--------------------------------|----:|----:|
|Live page source|`web/hosts.js`; Arena v31 `settings.js`; End Game v12 `castle-audio.js`, `castle-ui.js`, `dialogue.js`, `main.js`, `quality.js`, `voice-lines.js`; Fire v2 `garage.js`, `race.js`; League v4 `ui.js`|11|3,449|
|Frozen page source|Arena v28–v30 `settings.js`; all 34 End Game v1–v11 scripts; League v2–v3 `ui.js`|39|7,561|
|Game landing source|`web/games/arena/landing.js`, `web/games/league/landing.js`|2|328|
|Lab runtime source|Julibrot `lab.js`, `main.js`, `worker.js`|3|1,181|
|Browser, capture and visual tools|The 24 non-test `tools/**` files named browser, capture, gallery, preview, trailer, UI, visual or draft|24|7,682|
|Browser and network smokes|The 14 non-test `tools/**` files named bindings-smoke, landing-smoke, network, prove, public or public-release|14|2,783|
|Publishers and release helpers|The 11 non-test `tools/**` files named publish, release-book or release-scope|11|1,175|
|Tool asset/data authoring|`tools/v31/build_shotgun.cjs`, `tools/v31/shotgun-events.cjs`|2|232|
|Node tests|17 `tools/**/*.test.{mjs,cjs}` files, `web/hosts.test.mjs`, `deploy/check-hosts.test.mjs`|19|3,384|
|Deploy runtime|`deploy/check-hosts.mjs`|1|395|
|Generated asset source|`assets/end-game/v10/voice-lines.js`|1|33|
|Total|Every tracked `.js`, `.mjs` and `.cjs` outside `/pkg/`|127|28,203|
|Loader branch snapshot|`web/loader.js` and `web/loader.test.mjs` on the in-flight `sokol/lane/loader` at `d19f70c9`|2|1,222|
|Post-loader total|Develop plus that branch delta|129|29,425|

The 39 frozen external scripts break down as Arena v28–v30 at 3 files and 1,137 lines, End Game v1–v11 at 34 files and 4,651 lines, and League v2–v3 at 2 files and 1,773 lines.

The 68 files under `tools/**`, tests included, break down as `end-game` 4/511, `league` 19/3,808, `trailer` 5/832, `v22` 1/144, `v23` 1/214, `v24` 2/477, `v25` 2/607, `v28` 3/746, `v29` 8/1,753, `v30` 10/2,170 and `v31` 13/2,577, where each pair is files/lines.

### Inline scripts

There are 37 tracked HTML files with 51 inline script blocks, 19,295 `wc -l` lines of HTML and 12,842 lines between the script tags; HTML files whose scripts are all external are outside this count.

|Pages|Files|Blocks|HTML lines|Inline lines|
|-----|----:|-----:|---------:|-----------:|
|Current source copied by the full Pages assembly: root hub, Arena v31, Arena v0, Kings v1, what-is-this v1, Julibrot drive|6|7|4,862|3,814|
|Frozen page source: Arena v0 and v7–v30, Fire v1, League v1; Arena v0 is also in the preceding assembly row because the script currently rewrites it|27|40|12,947|7,798|
|Developer lab pages: Heap bench/index/spike, Julibrot whole-grid oracle, Layer index|5|5|1,566|1,248|

The overlap is intentional and exposes a policy defect: `web/games.json` marks Arena 0.0.0 `live: false`, but `deploy/deploy-pages.sh` calls it `ARENA_V0_LIVE`, removes it from the seed and recopies its source and the current Arena wasm at every release; the independent repair is tracked in the [platform web deploy backlog](backlog.md#platform-web-deploy).

The individual page measures are exhaustive below; a repeated range states the per-file count, not a combined count.

|HTML page|Blocks|HTML lines|Inline lines|
|---------|-----:|---------:|-----------:|
|Arena v0|1|80|18|
|Arena v7–v9, each|1|268|142|
|Arena v10|1|269|142|
|Arena v11|1|278|150|
|Arena v12|1|438|289|
|Arena v13|1|452|289|
|Arena v14–v17, each|1|493|309|
|Arena v18|2|565|355|
|Arena v19|2|599|370|
|Arena v20|2|618|370|
|Arena v21|2|627|370|
|Arena v22–v23, each|2|628|370|
|Arena v24|2|626|370|
|Arena v25–v27, each|2|627|370|
|Arena v28|2|557|357|
|Arena v29|2|558|357|
|Arena v30|2|620|375|
|Arena v31|2|627|381|
|Fire v1|1|78|18|
|Kings v1|1|817|517|
|League v1|1|669|456|
|what-is-this v1|1|2,438|2,262|
|Root `web/index.html`|1|772|527|
|Heap `bench.html`|1|322|236|
|Heap `index.html`|1|439|349|
|Heap `spike.html`|1|114|71|
|Julibrot `drive.html`|1|128|109|
|Julibrot `whole-grid-oracle.html`|1|333|314|
|Layer `index.html`|1|358|278|

The current tree has Arena page source for v0 and v7–v31, not every integer v0–v31: Pong v1 is materialized from commit `e7b85e8` during assembly, and other absent historical paths live only in the frozen publication seed.

### What ships

`deploy/deploy-pages.sh` starts from the frozen `gh-pages` publication record, replaces current surfaces, and retains older directories from the seed; source-tree presence alone therefore does not prove that a script ships.

|Assembly treatment|Source scripts selected from this tree|Files|Lines|Boundary|
|------------------|--------------------------------------|----:|----:|--------|
|Root|`web/index.html`, `web/hosts.js`; `games.json` and generated `server.json` data|1 external plus 527 inline lines|1,052 script lines|DOM, host book, catalog, sockets; no wasm in `hosts.js`|
|Arena current|v31 `index.html` and `settings.js`|1 external plus 381 inline lines|847 script lines|DOM, host selection, socket protocol and arena wasm glue|
|Arena v0 exception|v0 `index.html` plus the current Arena generated binding and wasm|18 inline lines|18 script lines|DOM and wasm glue; currently rewritten despite the frozen label|
|Fire current|v2 `race.js`, `garage.js` and `index.html`|2|503|DOM, host selection and Fire wasm glue; the wasm owns the game socket|
|Kings current|v1 `index.html`|517 inline lines|517 script lines|DOM, host selection, socket messages and Kings wasm glue|
|League current|every regular non-`pkg` file under v4, including `ui.js` at the study baseline|1|1,155|DOM, host selection, page-local JSON command bridge, generated roster, phase and lobby data, and wasm glue|
|what-is-this current|v1 `index.html`|2,262 inline lines|2,262 script lines|DOM, diagnostic wasm glue and optional report HTTP; no game socket|
|End Game current|v12 `main.js` and `quality.js` only|2|487|DOM and End Game wasm glue; no socket|
|Julibrot current|`main.js`, `lab.js`, `worker.js`, `index.html`, `drive.html`|3 external plus 109 inline lines|1,290 script lines|DOM, app wasm glue and worker messages; no socket|
|Generated bindings|root and per-page `pkg/*.js` from wasm-bindgen|excluded from the 127-file source inventory|generated|wasm ABI|
|Historical pages|Everything the assembly does not replace|not measurable from develop alone|seed bytes|frozen DOM, wasm and, for old online pages, direct sockets|

The explicit source-copy set is 10 external files and 4,317 lines plus 6 HTML files carrying 3,814 inline lines; generated wasm-bindgen glue and retained seed bytes are additional shipped JavaScript.

The End Game row initially appeared to expose a deploy defect because v12 `main.js` imports `dialogue.js`, `castle-audio.js`, `castle-ui.js` and `voice-lines.js`, totaling 313 lines, but the assembly's tracked live-directory copy already supplied those four modules and the ten audio files before the typed conversion. The typed pipeline now checks the emitted sibling-import closure explicitly and retains the tracked runtime-asset validation.

The two game landing modules are not copied by the full Pages assembler; League has a separate scoped publisher, and the Arena landing page depends on its historical publication path.

Developer-only surfaces are `tools/**`, all `.test` modules, the asset-side voice-line file, the Heap and Layer pages, Julibrot's whole-grid oracle, and any landing publisher or smoke until a separate publication command selects it.

### Boundary map

|Group|Reads or calls|
|-----|--------------|
|Live and frozen online pages|DOM, wasm-bindgen modules, `hosts.js` or inline host discovery, JSON socket frames using `C2S`/`S2C`; League's page crosses a separate, locally described JSON wasm bridge while Rust handles its socket protocol|
|Offline game pages|DOM and wasm-bindgen modules; End Game also uses media and Web Audio|
|Root hub and landings|DOM, `games.json`, `server.json`, `hosts.js`, story/media files and host probes; no game wasm on the hub|
|Julibrot|DOM, wasm-bindgen modules and worker messages|
|Heap and Layer HTML labs|DOM plus their lab wasm or browser primitives|
|Browser/capture tools|Browser automation against the real DOM and generated wasm, screenshots, traces and local/public HTTP surfaces|
|Network smokes and publishers|HTTP, WebSocket, `games.json`, `server.json`, release trees and scoped publication destinations|
|Node tests|Node assertions, passive DOM/socket/filesystem doubles and the modules under test|
|`deploy/check-hosts.mjs`|`games.json`, `server.json`, dynamically imported `hosts.js`, mirrors and real WebSockets; no DOM or wasm|
|Asset voice lines|Static generated data imported by End Game source; no DOM, socket or wasm call|

## What “no naked JS, then no naked TS” can mean

### Candidate A: checked handwritten TypeScript

Convert each editable `.js`, `.mjs`, `.cjs` and inline block to pedantic TypeScript, require imports from the generated Rust boundary declarations, compile it, and ship only emitted `.js`, `.mjs` and `.cjs`; keep the canonical behavior in `.ts.j2` templates, with `.mts.j2` and `.cts.j2` variants where Node output kind matters, so Minijinja renders untracked compiler inputs rather than leaving bare `.ts` files in the tree.

This is Stage 1 and it delivers the enum guarantee: a Rust variant changes a mandatory generated union in the same artifact build, and an exhaustive consumer fails `tsc` without any handwritten copy of the discriminant list.

### Candidate B: templates without generated contracts

Moving the same page and tool bodies into per-surface `.ts.j2` files and rendering them through Minijinja produces no tracked `.ts`, but without mandatory generated imports a template containing page branches, DOM mutations and messages is only handwritten TypeScript in a different suit.

This is rejected as a standalone end state: the Stage 1 source-AST gate must prevent stringly boundary replicas, unchecked casts and other escapes from the generated contracts.

### Candidate C: Rust-owned behavior and generated adapters

Move protocol handling, state transitions, validation and application behavior into Rust crates compiled either to the existing game wasm, the loader wasm or a small tool binary; describe DOM elements, events and command bindings as Rust data; let a small fixed set of generic templates emit only imports, typed adapter calls, worker startup and Node entry points.

This is Stage 2 where it pays: it removes duplicated state and validation, but it is not necessary for the enum guarantee because Candidate A already compiles every boundary use against the same derived schema.

The honest staged invariants are precise: “no naked JS” means no editable shipped script that is not `tsc` output from a source checked against generated declarations, and “no naked TS” means no handwritten TypeScript outside the explicit `.ts.j2` legacy-template class and no handwritten boundary declaration; legacy behavior templates may remain indefinitely.

Stage 2 candidates qualify when they speak a generated protocol, own consequential state transitions or runtime validation, duplicate behavior across runtimes, or have a measured maintenance defect; DOM-only glue remains a template unless a concrete size, correctness or reuse result makes the Rust move worthwhile.

## Generator design

### Feed comparison

|Feed|Tagged unions and rename rules|Defaults and option fields|Added variant|Stale output|
|----|------------------------------|--------------------------|-------------|------------|
|`serde_reflection` trace|Reject: its documented unsupported idioms include `serde(tag = ...)`, the representation used by all four `C2S`/`S2C` enums and League `Cmd`|It observes Serde formats but does not carry the directional absent-versus-null contract needed here|Every enum must be traced separately and incomplete coverage is a trace error|A registry file can still be stale unless generation and shipping are one command|
|Direct `syn` parse of `proto.rs`|Can read the literal `tag` and `rename_all` attributes, but duplicates Serde's attribute semantics and does not see type resolution, expanded macros or active `cfg` by itself|Can spot `Option` and `serde(default)` syntax, but must reimplement skip, rename, flatten and custom-default behavior|A parsed variant is visible automatically|Impossible only if deploy renders from the parsed current checkout into staging; a checked-in result can drift|
|Registration derive on each boundary type|Recommended: the compiler expands it on the same enum item and it rejects unsupported Serde shapes; use Serde's attribute parser rather than a second casing table|Records wire direction, nullable and absent `Option`, defaulted-deserialize omission for other field types and serialized omission separately; trait bounds resolve registered nested types|The derive emits the new variant descriptor in the same compile and a variant-count test forces a new wire sample|Impossible when deploy consumes only this invocation's staging output; possible if generated files are checked in or copied from `web/`|
|wasm-bindgen `.d.ts`|Exact for exported ABI functions and exported wasm-bindgen classes/enums, but JSON strings and `JsValue` remain opaque and therefore reveal none of `C2S`, `S2C`, `Cmd` or loader event fields|Exact only for types wasm-bindgen understands; it cannot infer Serde omission or a manually assembled `Reflect` object|Only an exported wasm-bindgen signature change appears|Fresh when emitted beside the same wasm invocation; stale if an old `pkg` directory is reused|

The feed should therefore be the registration derive for Serde and catalog/book types, combined with wasm-bindgen's own generated declarations for the ABI; drop `--no-typescript`, and let Minijinja join both descriptions into the adapter's compile context rather than pretending either source covers the other.

The first derive must accept named structs, unit and named enum variants, explicit wire direction, `rename_all`, `tag`, `default` and `Option`, plus the production map-like newtype case at `league-core/src/proto.rs:303`: `C2S::Cmd(Cmd)` serializes as the intersection `{ t: "cmd" } & Cmd`, where the inner union contributes its `a` discriminator and fields, so the derive must merge the two object descriptors and reject a payload whose keys collide with the outer tag.

No `flatten`, `untagged`, `skip`, per-item `rename` or multi-field tuple variant occurs in the four current protocol files; the first derive should reject those shapes, custom serializers, unregistered generic instantiations and ambiguous integer lowering at compile time, which costs no current protocol coverage while keeping unsupported Serde semantics explicit.

For JSON, a top-level `Option<X>` field accepts either absence or `X | null` on deserialization, `serde(default)` also permits absence for other field types, and serialization requires the field as `X | null` unless an explicit non-Serde script lowering omits `None`, so the generator needs distinct input and output views.

The loader event descriptor owns the exceptional output omission rule for non-applicable fields, while one native lowering shared by tests and `wasm.rs` walks the pinned camel-case key table, converts byte counts to JavaScript numbers with `as_f64` and omits absent values; generated declarations must preserve that actual object shape.

### Shared shader machinery

The script generator should share `ember-shader`'s pinned Minijinja 2.24.0, embedded production-template registry, strict undefined behavior, Rust-owned metadata/context, deterministic render, stable source hash, no global mutable cache, exact rendered-byte tests, per-emission provenance and the production-template test pattern.

It should not share WGSL-specific type-layout metadata, binding records, emission syntax, naga parsing or shader validation; TypeScript validation belongs to `tsc`, and JSON schema validation belongs to a JSON-schema checker generated from the same boundary description.

### Execution point

|Place|What it can guarantee|Why it is or is not sufficient|
|-----|---------------------|------------------------------|
|Package `build.rs` into `OUT_DIR`|Cargo reruns on declared Rust/template inputs and the package cannot compile without generation|A build script runs before its own crate and cannot call that crate's derived registrations; another crate can own the types, but deploy still has to find the correct opaque `OUT_DIR` and can copy old `web/*.js` instead|
|Workspace `xtask`|One explicit command can build schemas, render all targets, run `tsc` and compare checked-in output|It is not compile time unless every CI, test and deploy caller invokes it; checked-in output admits stale commits between regeneration and checking|
|Workspace generator crate invoked by `deploy/deploy-pages.sh`|It compiles against current core crates, renders into a fresh release staging directory, consumes `.d.ts` from the just-built wasm and hands only successful `tsc` output to assembly|Recommended: the shipped JavaScript has no source path except the current Rust/template compilation, and a failed generator or compiler leaves no publishable tree|

“At compile time” should mean release-artifact compile time, not a source-tree rewrite: `deploy/deploy-pages.sh` builds wasm, runs wasm-bindgen with TypeScript enabled, runs the Rust generator into `target/web-generated/$SOURCE_SHA/ts`, runs pinned `tsc` into the sibling `js` directory, verifies its manifest and copies only that `js` directory into the Pages staging tree.

The generator should emit type-only discriminated unions for every `C2S`, `S2C` and League `Cmd`; directional input/output structs; loader `Phase`, `Status`, event and method-return shapes; wasm glue declaration refinements; `GameCatalog`, `GameRelease`, `HostBook`, `HostEntry` and mirror types; and JSON Schema for `games.json`, `server.json` and mirrors.

Dynamic per-game host keys should be template-literal key types derived from the `GameId` union, with bracket access required by TypeScript, while a generated runtime decoder narrows third-party JSON and WebSocket data from `unknown` before code uses it.

### Proof from Rust to rendered TypeScript

Each derive should emit a stable descriptor and variant count; the registration table names every top-level direction, and compilation fails if a nested named type lacks the descriptor trait.

A Rust test should construct one explicit wire sample per enum variant, assert the sample count equals the derived variant count, serialize each sample through `serde_json`, and compare tag name, tag key, present fields, omitted default fields and null options against the descriptor; a new variant therefore breaks the sample-count test before it can be absent from the proof.

A second Rust test renders every production template twice, requires byte equality and the stable hash, parses the generated declarations with the pinned TypeScript compiler in the server gate, and checks a compile-fail fixture in which an exhaustive consumer omits one generated variant.

Catalog tests should deserialize the real `web/games.json` through the Rust model, validate the generated JSON Schema against that file, and require the deploy manifest's live path and protocol fields to come from the same model; host-book tests should run the current hostile-input fixtures through the generated decoder before `hosts` logic.

## Pedantic TypeScript contract

The browser base configuration should be exact and checked in as follows; generated paths are illustrative build-staging paths, not tracked outputs.

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ES2022",
    "moduleResolution": "Bundler",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "types": [],
    "strict": true,
    "noUncheckedIndexedAccess": true,
    "exactOptionalPropertyTypes": true,
    "noImplicitOverride": true,
    "noPropertyAccessFromIndexSignature": true,
    "noFallthroughCasesInSwitch": true,
    "useUnknownInCatchVariables": true,
    "verbatimModuleSyntax": true,
    "isolatedModules": true,
    "noImplicitReturns": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "allowUnreachableCode": false,
    "allowUnusedLabels": false,
    "forceConsistentCasingInFileNames": true,
    "skipLibCheck": false,
    "noEmitOnError": true,
    "sourceMap": false,
    "declaration": false,
    "removeComments": true,
    "newLine": "lf",
    "rootDir": "target/web-generated/ts",
    "outDir": "target/web-generated/js"
  },
  "include": ["target/web-generated/ts/**/*.ts"]
}
```

Worker projects extend that file but replace `lib` with `ES2022` and `WebWorker`; browser and worker libraries must not be combined because their ambient globals conflict.

```json
{
  "extends": "./tsconfig.web.json",
  "compilerOptions": {
    "lib": ["ES2022", "WebWorker"],
    "rootDir": "target/web-generated/worker-ts",
    "outDir": "target/web-generated/worker-js"
  },
  "include": ["target/web-generated/worker-ts/**/*.ts"]
}
```

Node ESM sources use `.mts` and emit `.mjs`; CommonJS sources use `.cts` and emit `.cjs`; their project replaces `lib` with `ES2022`, selects `module` and `moduleResolution` `Node16`, and loads a Node 24 declaration package pinned in the lockfile.

```json
{
  "extends": "./tsconfig.web.json",
  "compilerOptions": {
    "module": "Node16",
    "moduleResolution": "Node16",
    "lib": ["ES2022"],
    "types": ["node"],
    "rootDir": "target/web-generated/node-ts",
    "outDir": "target/web-generated/node-js"
  },
  "include": ["target/web-generated/node-ts/**/*.mts", "target/web-generated/node-ts/**/*.cts"]
}
```

With `verbatimModuleSyntax`, generated `.mts` files use ESM imports and exports while generated `.cts` files use TypeScript's `import name = require("module")` and `export = name` forms rather than ESM syntax that cannot be emitted as CommonJS.

Every relative import specifier names the emitted `.js`, `.mjs` or `.cjs` path, `verbatimModuleSyntax` makes type-only imports explicit, and the tracked HTML shells contain external module tags rather than inline bodies.

`strict` does not forbid an explicit `any`, and `moduleResolution: "Bundler"` accepts relative specifiers that a native browser cannot resolve, so a source-AST gate using the pinned TypeScript compiler must reject `AnyKeyword`, `@ts-ignore`, unchecked double assertions, extensionless or TypeScript-suffixed relative imports, and declarations imported from generated wasm glue that expose `any`; JSON parsing, `postMessage`, errors and wasm `JsValue` enter as `unknown` and pass a generated decoder or local type guard.

Every 64-bit integer is a field-level contract rather than a generator default. Fields whose identity is compared or returned unchanged declare `exact` and render as `bigint`; fields with a stated safe-integer engineering bound declare `precise` and render as `number` with that bound in the declaration. Both the derive and generator refuse an undeclared 64-bit field. Every declaration carries a one-line reason at the field explaining why identity matters or why its bound holds, and the commit that introduces or changes it states the justification in its body so review can check the records the derive cannot. This representation metadata does not alter JSON: an exact JSON number that can exceed 2^53 - 1 still needs a token-preserving parser, and a future string transport would be a separate wire change.

DOM lookup uses checked helpers that accept an element constructor and return its instance only after `instanceof`; nullable selectors stay nullable until tested, event targets are narrowed before property access, dataset and index-signature fields use bracket notation, and vendor-only APIs live in narrow declared interfaces rather than casts to `any`.

### Emitted JavaScript and size

`tsc` should perform syntax-preserving type erasure at ES2022 with no bundle, polyfill, down-level helper, source map or runtime TypeScript enum; protocol declarations are union types, not `enum` values, and their emitted stub is excluded from the deploy copy graph.

The sokol spike rendered 1,239 bytes and 27 lines of type-only Fire protocol TypeScript into a 63-byte, 2-line module stub; that stub carries no runtime value and should not ship.

A pedantic conversion of the real 24-line, 848-byte Julibrot worker emitted 34 lines and 1,299 bytes, a 451-byte or 53.2% increase, because honest narrowing added a runtime guard; this disproves a blanket promise that typing never changes bytes even though TypeScript annotations themselves erase.

Each migration lane must therefore record raw and gzip bytes for every emitted module and the wasm before/after; pure type generation has a zero-shipped-byte budget, adapters may not introduce a helper or bundler runtime, and logic moved into Rust must stay within a separately approved wasm and total-page budget rather than being hidden as TypeScript overhead.

No current `include_bytes!` site includes web scripts, so `tsc` output does not directly enlarge today's wasm assets; moving page logic into wasm can enlarge the bundle, and existing embedded-asset ceilings remain unchanged unless a measured lane explicitly re-baselines them.

## Toolchain and pipeline

Phase 0 added the tracked package and lock files, three pedantic TypeScript projects, Node 24 declarations, wasm-bindgen declarations, the `typed web` CI job and the generated-boundary release gate. Phase 1 adds the three emitted Node suites, the rendered-source AST gate and the Pages rebuild of the emitted host tool under Node 24.20.0.

The implementation pin is Node 24.20.0 and TypeScript 5.9.3, the versions measured by the spike: the lockfile is authoritative, `npm ci` is the only install path, and the host SDK TypeScript extension, sokol/osprey build pods and CI must print and compare their active versions with the lock before compiling.

The spike used Node v24.20.0 and TypeScript 5.9.3; `npx -y typescript@5.9.3 tsc` could not select a binary under npm 11.19.0, while `npx -y --package typescript@5.9.3 tsc` worked, so release automation should use the lockfile's `npx --no-install tsc` rather than a network install.

Phase 0 removed `--no-typescript` from the executable and header recipes, made the wasm-bindgen shim emit the expected declarations and taught assembly to stage them as compiler inputs.

The `typed web` CI job sets up exact Node 24.20.0, runs `npm ci`, stages the wasm-bindgen declarations needed by converted games, runs the generator check, every TypeScript project, the four suites converted so far and the generated-tree manifest. Later phases add their remaining declarations and suites to the same data-driven staging and emitted runners as they convert them.

`deploy/tests/test-typescript.sh` pins the configs, rejects forbidden handwritten outputs and AST escape hatches, checks generated hashes and compile-fail fixtures and runs each emitted suite by explicit path. `test-pages.sh` proves the assembler copies only the four named emitted browser modules. `deploy/tests/run.sh` lists the TypeScript suite; callers select required execution with `EMBER_TYPED_WEB_REQUIRED=1`.

The lane-6 named-import gate cherry-pick recorded its original `git diff --check` measurement over `cc614f4a` through `bcf0577c` rather than only its immediate parent `4089821c`; its rebased copy is `24dec0cf`.

On sokol and osprey, the same release command runs Rust/wasm builds and `tsc`; the workstation remains an editor and transport endpoint, and CI becomes the independent Node owner rather than trusting a developer's extension.

The template wrapper earns its place over tracked `.ts` plus the same AST gate by giving every shipped script one render path and provenance manifest, prepending generated boundary imports outside the template-controlled body so they cannot be omitted, registering every production template in the same embedded registry and stable-hash tests as `ember-shader`, and leaving no bare `.ts` for a stray compiler invocation to accept outside the gate. The generator emits an unshipped rendered-to-template line map beside each staged input; `test-typescript.sh` and `deploy-pages.sh` pipe compiler output through its error printer so diagnostics report the canonical template path, line and column while retaining the rendered coordinate.

For a live page at `web/games/ID/vN/`, Stage 1 tracks its handwritten `.ts.j2` behavior template, a tracked HTML shell with only external module tags, styles and media; generated declarations are mandatory template inputs, `.ts` and `.js` appear only under `target/web-generated/$SOURCE_SHA/games/ID/vN/`, the assembler copies that generated `.js`, and a gate rejects a tracked editable `.js` or bare `.ts` beside the page.

Stage 1 tracks no bare `.ts`, `.mts`, `.cts` or emitted JavaScript: handwritten behavior lives in `.ts.j2`, `.mts.j2` or `.cts.j2` legacy templates, generated declarations and rendered compiler inputs live under `target`, and immutable frozen JavaScript remains under the governing historical-artifact exception.

The 4,202 lines in the 20 current Node suites cannot be generated from the product definitions they test without destroying their independence, so all remain handwritten tests under the legacy-template rule: 17 suites under `tools/**` plus the `web/hosts`, `web/loader` and `deploy/check-hosts` suites become `.mts.j2` or `.cts.j2`, import generated types wherever they touch a boundary, render to the Node TypeScript staging tree, compile under Node16 rules and run against emitted modules.

The existing `/target` ignore already covers the recommended generation directory and `/web/pkg/` covers generated wasm bindings, so no broad new ignore is needed; if any generator writes under `web/`, add one exact generated-directory rule and make deploy refuse output whose source manifest does not name `HEAD`.

## Frozen versions

`docs/branching.md` preserves the `gh-pages` publication record, `docs/versioning.md` treats historical version slots as stable release identities, and `deploy/deploy-pages.sh` says older version directories stay untouched in the seed; byte identity, not semantic equivalence, is the relevant record.

|Policy|Result|Publication consequence|
|------|------|-----------------------|
|Convert frozen source in place|The repository can report fewer JavaScript sources, but generated formatting and guards change bytes|The tracked reconstruction no longer matches the published page even when behavior is intended to match; copying it later overwrites the record|
|Leave frozen bytes and convert only editable/live versions|Historical JavaScript remains as an explicit artifact exception|Existing publication bytes and hashes remain valid; the literal claim “no JavaScript anywhere” must be narrowed to authoritative editable source|
|Regenerate every frozen page from templates plus frozen protocol definitions|Old pages gain the new pipeline only if every historical Rust/wasm ABI, template and toolchain is recoverable|Even a correct regeneration is a new byte sequence and therefore a republication, not preservation; missing v1–v6 Arena source makes complete reconstruction impossible from develop alone|

The second policy governs game bundles and the archived `gh-pages` publication record. A page may receive a declared, mechanically checked care edit under `docs/versioning.md` while its glue, wasm and other retained files remain the archive's bytes. These on-ice script units remain historical artifacts; all new behavior is typed generated source. The import and initializer argument for the shared `wasm-progress.js` helper do not require retyping the surrounding JavaScript. A larger security or accessibility repair must establish its own bounded exception or move new behavior to a typed module; the exception does not permit new untyped inline behavior.

This recommendation intentionally does not satisfy the unqualified phrase “every script in the repo”; satisfying that phrase requires abandoning byte identity or disguising archived JavaScript with another extension, and the latter would improve neither typing nor provenance.

## Ordered staged phases

Lines below are measured current script or protocol lines; Stage 1 is a sequence of conversion lanes, and Stage 2 admits one surface at a time only after a measured case for moving its behavior.

### Stage 1: generated contracts and legacy TypeScript templates

|Phase|Bite|Size|What it proves|Required verification|
|----:|----|----|--------------|---------------------|
|0|Generator foundation complete (`0fc21b6a`, `a9464c1b`, `264273a3`, `240554ab`): registration derive, descriptors, declaration templates, catalog/book Rust models, wasm-bindgen declarations and configs, plus the wasm-bindgen flag, shim, copy and documentation path|4 protocol inputs/3,252 lines plus loader Rust 3/1,028 at `d19f70c9`; at most 1,300 new lines|One compiler-owned schema renders protocol, ABI and JSON artifacts without checked-in output, including League's intersected `t` and `a` discriminators|Rust unit/oracle tests, deterministic render hashes, real catalog schema validation, `.d.ts` Pages fixture, clean and deliberate-fail `tsc` fixtures|
|1|Complete (`7d5b4692`, `45e0a3ff`, `1e289ef6`, `9ab9cb91`): hosts, loader, emitted host gate and all three independent suites are checked legacy TypeScript templates|6 files/3,721 lines at `1b620127`; templates 4,511 lines, +790 total (+422 production, +368 tests)|Rust loader events and catalog/book data reach browser and Node through mandatory generated types; hostile inputs narrow from `unknown`; the assembler ships only two named emitted modules|Pedantic `tsc`, three rendered suites, source-AST fixtures, `test-pages`, module graph, raw/gzip JavaScript and byte-identical loader wasm|
|2|Complete (`d1c679a9`, `24dec0cf`, `f8778f58`, `a89dc0cf`, `74fb87c3`): Fire current page and protocol|2 files/535 script lines measured at `cc614f4a` by `wc -l web/games/fire/v2/{race,garage}.js`; Fire protocol input 615 lines at `cc614f4a`|The smallest live game's templates compile against generated `C2S`, `S2C` and wasm declarations even though socket ownership stays in wasm|Fire core/client tests, generated union oracle, browser race/garage smoke, Pages fixture, size comparison|
|3|Complete (`f93ba07`, `6029a92`): Kings current page|1 HTML block/517 non-blank script lines; Kings protocol input 883 lines; template 961 non-blank lines, +444 before documentation exclusion|The emitted module's direct socket messages, DOM and wasm glue consume generated Kings, loader, host-book and wasm declarations; every server variant is exhaustive|Kings protocol/server tests, rendered Node/browser page smoke, no-inline check, Pages fixture, size comparison|
|4|Complete (`bd92e153`, `9674cc28`): League current page|1 file/1,202 lines at `041ac4ce`; template 1,538 lines; League protocol input 589 lines at `041ac4ce`, handled in Rust|The emitted UI consumes generated League wasm, loader, host-book, roster, phase and lobby declarations; one page-local section describes the still-loose command, state, data and binding JSON strings, including the pre-frame placeholder|League core/client tests, Rust-written bridge fixtures and emitted UI tick, Pages fixture, size comparison; generated-command compile-fail fixture deferred with the Rust-owned JSON command union|
|5|Converted (`e9093e6c`); real-browser controls and network smoke pending: Arena current controls and inline page|1 external/466 plus 381 inline lines; Arena protocol input 1,357 lines|The largest protocol and dynamic settings DOM compile without unchecked indexed access while the body remains a template; the generator reads the shared Arena bridge records without the client runtime|Arena protocol/client tests, rendered settings and emitted-main boot tests, browser controls/network smoke, no-inline check, Pages fixture, size comparison|
|6|Complete (`9477b00c`, `1fc2c6eb`, `df46e9c4`, `789f16da`): End Game v12's six modules and four tool tests are checked legacy TypeScript templates, with a fifth emitted-main boot suite|6 templates/1,268 lines from 821 source lines at `aa4d344e`; 5 suites/961 lines from 4/511, +447 production and +450 test lines|Audio, media, DOM and wasm glue use generated declarations; the exact six-module import closure is emitted and assembled after live-source copying; the earlier deploy already shipped all six through its tracked directory copy|Five rendered Node suites, End Game core/client tests, DOM-double loader hand-off, import closure, Pages emitted-byte fixture, size comparison|
|7|Complete (`ef41b9dc`): what-is-this inline application|1 HTML block/2,262 script lines; one checked template|The largest inline surface becomes an external checked template without losing progressive failure handling|Rendered diagnostic tests, browser stages, optional-upload doubles, no-inline check, size comparison|
|8|Compiler conversion complete (`70533b1a1698e4189fadaaca10571617a9a70299`); served browser proof outstanding: Julibrot current graph, including the drive script|3 external files/1,181 plus drive 109 inline lines at `041ac4ce`; 4 checked behavior templates and one rendered boot test|Main-thread, worker and wasm message shapes compile under separate DOM and WebWorker projects; generated live Rust declarations and native parity-tested owned wire descriptions cover the typed boundary|Julibrot suites, worker ABI tests, drive browser proof, no-inline check, size comparison|
|9|Converted (`d7fdd0ffb531faf86adfbc2fbc4902f9238e4f56`, `08c8c738f70a7fdab5e0cf0902a194d4df635108`); browser verification open: root hub, two game landings and four developer lab inline pages|Hub 527 inline, landings 2/328, developer labs 4/934 inline: 7 surfaces/1,789 script lines; Julibrot oracle is separate|DOM-only templates, catalog narrowing and separate scoped publishers work without inventing protocol types|Hub and landing browser smokes, lab oracles, catalog schema check, no-inline check, scoped publish fixtures|
|10|Complete (`69431544a3699865075bed692fe4b7f97fb90337`): League tools, including their Node tests|19 files/3,895 lines at the combined base `95e1f8c7f70d675bf37b66068b1d4fe580e4dff9`; 19 templates/4,272 lines plus a 66-line browser type helper, +443 lines|The mixed browser, network, CommonJS and publication family retains its emitted commands and consumes generated Rust boundary types; ten browser-driving tools are roots in the DOM-enabled Node16 project, while nine nonbrowser tools are roots in the general Node project|Rendered Node suites and isolated dry-runs, Node16 `.cts` to `.cjs` and `.mts` to `.mjs` checks, no tracked emitted files; browser and live-network runs remain open|
|11|Compiler conversion complete (`b76d22c229458aeb71fab5461e69da430453d4e4`, `2911aea529361230ad0aa14442f01e73fef95c85`, `14a612c4bfb32a5fbb2c17ab620c6fa13a14fd13`, `45ebfa8a5e1f67b7ca28b046da7578e23f874726`, `bf2ed1fd85af4fd9d9281187f5f516d1c3b66709`, `617a839b79b01f488ffc0840a67fdb91b1e2678b`, `b732a843b73c81d0b51e11e7bcfc08d9e33f7fff`, `43d558bb48639950f18169b2f5315defd2b3ea5f`, `22cefcdcec841409b60da0b10f58559d213045c4`): trailer and v22–v25 tools; browser and public-network runs pending|11 files/2,274 lines at `e95f31e8`; 11 Node and 7 browser templates plus 8 test templates|Browser capture and mixed public/network automation retain emitted entry points under Node/web projects and generated Rust types; supported exported page functions and their nested functions in separate `.browser.ts` modules are checked for module-scope references; protocol 17–21 historical JSON shapes remain named locally|Rendered suites evaluate serialized callbacks in page-only contexts, local network fixtures, emitted-extension and size checks passed; real browser and public-network runs remain open|
|12|Converted (`14d32c48c7e70f5f6883372a0465baf9deb56673`); browser, network and publisher runs pending: v28–v29 tools|11 files/2,499 lines at `55ee1911`; 11 templates/2,746 lines plus a 10-line shared type template|Historical automation consumes generated catalog, host-book, Arena wire and bridge configuration models without a handwritten boundary copy; browser drivers compile in their own DOM project. Direct `JSON.parse` assertions, parsed socket frames and page-state reads are declared exceptions to `unknown`-then-guard where a new guard would change accepted historical inputs; the dynamic environment-selected Playwright load remains a call.|Rendered Node suites and publisher preservation fixtures passed, and all 11 emitted tools pass syntax checks; browser/network smokes and publisher runs pending|
|13|Complete (`1060432b71e7c2ac13338cec678d240fa82c6367`): v30 tools|10 files/2,174 lines at `041ac4ce`; templates 10/2,481 lines at `1060432b`|The historical tool family runs from checked emitted CommonJS paths with its arguments, roles and protocol 23 preserved; no assertion suite was added. Direct `JSON.parse` assertions and `release-book`'s parsed mirror-entry and protocol-23 Welcome casts are declared exceptions to the `unknown`-then-guard rule because narrowing them would change accepted historical inputs.|Thirteen rendered Node suites and seven emitted syntax smokes passed; publisher preservation passed offline, no emitted files are tracked; browser and public-network runs remain open|
|14|Compiler conversion complete (`37a678137307dc2fde92e84b26f5f8a63bac209e`, `9a15bd77e80f5ca8e3acedf447ce6b73567c1471`, `d8a3ad192f8e1944aeee7c575eacf933766dec5e`, `552419b501619a21e119a0a747fa8604eec1a54d`, `2d3a85d22b963514a5d6094d0b572f5421777660`, `36a5d2dafd025827aa28735c203ac33ea864c1aa`, `5a6be807eb053fbd7a7812ad982e7d6893370718`); external runs open: v31 tools and asset-side voice data|13 tool files/3,244 lines plus 1 asset file/33 lines at `728df0095898b5987422632a403b5a7697ad5466`; 13 templates/3,806 lines plus 1 asset template/34 lines at `5a6be807eb053fbd7a7812ad982e7d6893370718`|Current Arena automation and generated static data use checked templates and emitted entry points with no editable naked JavaScript in this family; the match driver asserts the live page's fullscreen-exit rung in both menu phases and awaits browser proof|Rendered Node suites and smokes, asset generation equality, publisher preservation, real browser and private-network runs, with external runs separately recorded|
|15|Node test closure|20 suites/4,202 lines already counted in phases 1, 6 and 10–14|Every independent assertion suite is a checked legacy template and CI runs the complete emitted test set; this audit adds no second conversion count|Central Node runner, source-AST gate, generated-type import audit, intentional product defect proving a test still fails|
|16|Frozen enforcement|39 external files/7,561 plus 27 HTML pages/7,798 inline lines, with Arena v0 counted in both policy sets|The existing publication policy is mechanically enforced without pretending archived bytes are editable source|Seed-directory hashes, Arena v0 preservation fixture and frozen allowlist exactness|

Phase 12's bound Arena wasm was built from the same node checkout path and target at combined base `3e62ea6448c9e2624dc40f7bdc28c57214f5db00` and source `6c16c6667d517484a0239aa698643a63a094c136` on 2026-11-29; replay source `14d32c48c7e70f5f6883372a0465baf9deb56673` leaves the Arena and tool code unchanged. It is byte-identical at both revisions: 44,328,253 raw bytes, 34,307,549 gzip bytes with Python gzip level 9 and zero modification time, SHA-256 `0804f85aecbd465c0f1eb43138cae9bcbd2350501e54586bc507b2f463ee598e`. The conversion changes no Arena production Rust.

Phase 12 sizes were measured on 2026-11-29 at earlier source `6c16c6667d517484a0239aa698643a63a094c136` against combined base `3e62ea6448c9e2624dc40f7bdc28c57214f5db00`. Each pair is original→emitted raw bytes and original→emitted gzip bytes, using Python gzip level 9 and zero modification time: v28 `browser-controls.cjs` 33,148→33,679 and 9,486→8,848, `public-release.cjs` 4,273→4,498 and 1,758→1,741, `settings.test.cjs` 6,372→6,248 and 2,200→2,088; v29 `browser-harbor.cjs` 23,835→25,382 and 8,615→8,315, `browser-parkour.cjs` 34,032→34,638 and 9,753→9,114, `network-parkour.cjs` 20,847→21,542 and 6,869→6,435, `public-release.cjs` 5,048→5,194 and 2,114→2,061, `publish-arena.cjs` 8,987→8,727 and 3,323→3,093, `release-book.cjs` 4,357→4,548 and 1,935→1,820, `release-book.test.cjs` 4,295→4,738 and 1,338→1,463, `settings.test.cjs` 6,372→6,248 and 2,201→2,089. The eleven commands total 151,566→155,442 raw bytes and 49,592→47,067 gzip bytes. The replay source `14d32c48c7e70f5f6883372a0465baf9deb56673` has identical eleven tool templates and emitted bytes. The shared type-only `arena-wire-number-view.cjs` emits no runtime import. No frozen game slot changed.

All 68 `tools/**` files and 13,839 lines are converted, none are retired: the 4 End Game tool tests/511 lines are in phase 6 and the remaining 64 files/13,328 lines are in phases 10–14, where one mechanical conversion rule preserves their executable verification and publication record more cheaply than 64 separate retirement reviews; the 17 tool test suites plus the three non-tool Node suites make the independently checked 20-suite total.

Phase 1 emitted sizes are `hosts.js` 24,069 to 15,494 raw bytes and 8,781 to 4,235 gzip bytes, `loader.js` 21,259 to 18,145 raw and 7,228 to 4,788 gzip, and `check-hosts.mjs` 18,048 to 11,778 raw and 6,714 to 3,583 gzip. The production budget count is 785 of 1,500 non-blank lines: 380 is the converted-module delta after excluding doc comments, and 405 is other production code; tests, fixtures, goldens, lockfiles and documentation are excluded. No phase 1 deliverable is deferred; later Stage 1 rows remain the standing backlog, and the release workflow deliberately does not duplicate the Pages-owned live host gate.

Phase 3 moves 517 non-blank inline script lines into a 961-line non-blank template. After excluding documentation comments from both sides — 44 in the inline body and 24 in the template — the converted-code delta is 464 lines and other production work adds 245, for 709 of the 1,000-line budget. The stamped-module verifier and the mechanism that reads its emitted-module list arrived with phase 2 and are reused unchanged, while the list itself gains the Kings module as an emitted and a stamped entry; this phase adds only the generic page-bootstrap tuple that rewrites a page's own module cache key to the deploy stamp. The inline body was 24,408 raw and 7,795 gzip bytes; the final emitted size is recorded by the lane report. The Kings wasm remains byte-identical.

Phase 4 measured the live `ui.js` at 60,068 raw and 18,803 gzip bytes before conversion and the emitted module at `9674cc28` at 75,690 raw and 21,058 gzip bytes after the Rust-fixture guards. The League wasm release build at `041ac4ce` is 15,931,115 bytes with SHA-256 `03f4611aa71d2dc9bf468487353e0589330a0200abc35410bc7104d86d05e137`; the final build has the same size and digest, as this phase changes no League production Rust. The page's JSON bridge goes through `cmd_json`, `start_online`, `set_bindings_json`, `state_json`, `data_json` and the binding readers; its socket `C2S`, `S2C` and `Cmd` handling remains in Rust, so importing those generated unions into the page would not check a crossed boundary. Generated `SlotInfo`, `Phase` and `LobbyInfo` do reach the page and are consumed there. The emitted UI smoke and Pages fixture run without a browser; staging-browser interaction covered the lobby, keybinds, champion select, practice match, shop, Escape menu and online lobby for the League series based on `041ac4ce`, before the v30 combination. The page keeps the small inline module bootstrap used by the landed Kings page and allowed by the TypeScript suite, although the earlier study wording called for external tags only.

Phase 5 sizes were measured on 2026-11-29 at combined-tree source commit `e9093e6cb4bebb7cf9b21e5e94ab1c5063525149` against original Arena base `041ac4ce05a8b1491bc8a9a33ac7ba4cab32cdee`, using gzip with mtime zero. The old external settings file to emitted `settings.js` is 32,301 to 36,749 raw bytes and 9,952 to 9,905 gzip; the old inline rumble body to emitted `rumble.js` is 1,935 to 877 raw and 976 to 454 gzip; the old inline page module body to emitted `main.js` is 18,156 to 15,418 raw and 6,400 to 4,659 gzip. These three script bodies total 52,392 to 53,044 raw (+652) and 17,328 to 15,018 gzip (-2,310). The Cargo Arena wasm is 45,676,145 to 45,676,016 raw and 34,776,671 to 34,774,359 gzip; its SHA-256 changes from `cc7d893d72e109c29ee2d2c5d671a80dfc6f28c962496a554d8e595bc73e5f39` to `9b10d786d1284992b1a9ec5620a9e64742022787dab11b72ea620386339cb805`. The wasm-bindgen `arena_bg.wasm` is 44,333,085 to 44,332,553 raw and 34,515,247 to 34,517,359 gzip, with SHA-256 `cf520327e337e816da358064acec1fb1afac75d4bd0a58403ae17b283f2dce28` to `c6e2a2b9669ed8b58f73bec16111e15477ad21c86b57bacc3f40882a25d184e7`. The bound file matches the earlier Arena source tree byte-for-byte, while Cargo's output differs by one byte after the rebase. The generated declaration golden tests keep the public Rust boundary checked; these byte measurements alone do not establish why Cargo's output changed. The live shell retains the Kings-form one-line inline module bootstrap permitted by the TypeScript gate; the study's earlier external-tags-only sentence is ahead of that landed practice. A classic settings script formerly began during HTML parsing, while the module now starts its settings and loader imports after `main.js` and its static dependencies load; the emitted boot suite proves settings settles before wasm and lobby listing survives its failure, but cold-load timing and controls/network behavior still need a real browser run.

Phase 6 emitted sizes, measured on a real prebuilt Pages assembly against the `aa4d344e` sources they replace, are `main.js` 32,931 to 44,079 raw bytes and 9,946 to 11,209 gzip bytes, `dialogue.js` 6,693 to 7,672 raw and 2,153 to 1,955 gzip, `castle-audio.js` 1,956 to 2,458 raw and 758 to 751 gzip, `castle-ui.js` 2,076 to 2,190 raw and 852 to 835 gzip, `quality.js` 1,549 to 1,781 raw and 619 to 625 gzip, and `voice-lines.js` 1,027 to 1,061 raw and 475 to 455 gzip: 46,232 to 59,241 raw, a 13,009-byte or 28.1% increase, and 14,803 to 15,830 gzip, a 1,027-byte or 6.9% increase. The raw growth is the runtime narrowing the conversion added, concentrated in `main.js`, which decodes every game-state field the page reads; four of the six modules gzip smaller than their sources because the added guards are repetitive. The End Game wasm and its glue pass through the assembly unchanged at `8ae20a76ad5cfe9c693d5123ef6865869347ab659e1fea27b932a5d9882e59cf` and `01c036bfdd61936c7b4ace677218d5281f2cc991b6fb785f85fcc9ae842a2e5b`, so nothing moved into Rust and the wasm budget is untouched.

Phase 11 sizes were measured on 2026-11-30 at source commit `22cefcdcec841409b60da0b10f58559d213045c4` against the eleven CJS files at `e95f31e8db89d9cc7a6c881c14bfabb5dba25352`, using per-file Node gzip. The old files total 2,274 lines, 124,753 raw and 46,358 gzip bytes; the eleven emitted Node modules total 108,618 raw and 37,790 gzip bytes. Their raw/gzip bytes are trailer `make-captions` 2,566/1,022, `title-card` 2,859/1,331, `contact-sheet` 2,787/1,328, `probe-look` 5,761/2,172 and `capture-gameplay` 16,319/5,174; v22 `browser-environment-smoke` 7,705/2,895; v23 `browser-grips` 11,833/4,282; v24 `network-smoke` 8,681/2,895 and `browser-ads` 16,185/5,498; v25 `network-harbor` 16,848/5,092 and `browser-harbor` 17,074/6,101. The seven additional emitted browser callback modules total 38,158 raw and 11,896 gzip bytes: trailer `contact-sheet` 101/110, `probe-look` 5,414/1,435 and `capture-gameplay` 7,096/2,025; v22 `browser-environment` 2,969/1,101; v23 `browser-grips` 2,700/1,054; v24 `browser-ads` 9,336/2,991; v25 `browser-harbor` 10,542/3,180. The combined eighteen runtime modules total 146,776 raw and 49,686 gzip bytes; the eight emitted Node test templates are unshipped. Actual Chromium and public-network runs remain open.

The protocol 17, 19, 20 and 21 capture and network fixtures retain local historical packet descriptions because the current Rust protocol differs. Their casts check only the tags and fields that the old tools required; a full guard would reject packets the old tools accepted. The probe and gameplay callbacks use generated live Arena fields only through `Pick` selections and retain casts after their old tag checks; they do not assert a checked seed or other unused field. The ADS inventory stays `unknown[]` because the callback serializes it without reading any scenario fields, so no Julibrot scenario registration or mirror is needed. Replacing these exceptions with full decoders requires versioned Rust-owned shapes and an explicit choice about historical input acceptance.

For the next browser-tool conversion, use separate `.browser.ts.j2` callback modules in the web project: `deploy/tests/test-typescript.sh` checks supported exported functions and their nested functions for module-scope value references, and refuses unsupported value exports; the browser project supplies DOM types without adding them to the general Node project. The v28/v29 in-file callback project remains useful for a driver that must share source-local types with its Node entry point, but either form still needs serialized-source fixtures for browser behavior.

Phase 7 moves one live inline script of 115,166 raw and 26,210 gzip bytes into a checked template whose emitted `main.js` is 125,845 raw and 28,367 gzip bytes, an increase of 10,679 raw bytes (9.3%) and 2,157 gzip bytes (8.2%), measured at `ef41b9dc` with `gzip -9 -n`. The source inline page has the same blob at `041ac4ce` and combined base `3c10f390`. The generated report description is a host-only mirror of the frozen v001 type in `what-is-this-boundary`; the generator's Linux normal/build dependency tree has 42 unique packages at the combined base and 43 with this owner. The page's optional upload envelope remains inside wasm. The cargo-produced `what_is_this.wasm`, rebuilt from one checkout path and target with one cargo home and toolchain, is 2,215,960 raw and 525,830 gzip bytes at base `3c10f390` (SHA-256 `b0381f643cbe38cb554d3a93300f03d22488ebf38fa090b6f61150c8899633b5`) and 2,215,960 raw and 525,828 gzip bytes at `ef41b9dc` (SHA-256 `954a04312404892d214af2b82dfe0346e3a301fb5f41894c6bbeed55c9363aec`). Only the custom `name` section differs in cargo's output; all other section payload digests match. Binding both with the same `what_is_this` output name gives byte-identical shipped `_bg.wasm` files of 1,122,748 bytes (SHA-256 `cd2b4c3d820ed0d8123e971b299c4dce8c989c63c33c923900bd33da905d743d`). The generated declaration golden is byte-identical to the application-owned mirror's golden. The Pages and emitted Node fixtures pass, including failed-wasm and distinct-realm Julibrot runs; a real-browser pass over all nine stages and an unshimmed Pages assembly remain open in the backlog.

Phase 8 emitted module sizes, measured 2026-11-29 at `70533b1a1698e4189fadaaca10571617a9a70299` against `041ac4ce05a8b1491bc8a9a33ac7ba4cab32cdee`, are `lab.js` 22,002 to 14,023 raw bytes and 7,308 to 3,419 gzip bytes; `main.js` 28,459 to 25,523 raw and 8,955 to 6,687 gzip; `worker.js` 848 to 1,663 raw and 429 to 683 gzip; and the drive's former inline script 5,354 to emitted `drive.js` 5,738 raw and 2,119 to 1,892 gzip. Gzip figures use `gzip -cn` over each source or emitted file; the drive source is the body of its module script element. `lab.js` and `main.js` shrink mainly because `tsc` strips their extensive source comments, even with new runtime guards; the new TypeScript annotations emit no bytes. `worker.js` grows because it checks the imported wasm namespace and message shape; `drive.js` grows because its former inline body gains checked import, row, options, DOM and failure boundaries, including the retained `requireNewScene` option. Native Rust parity tests, the compiled DOM and WebWorker projects, the rendered control-page boot test with a built-in row, and Pages fixtures ran; the served control page, its diagnostic embedding, the drive browser proof and public-network checks remain unrun.

The Julibrot wasm was rebuilt from one node checkout and target directory with the pinned toolchain at combined base `d7141b3663d880b1cb3ef004d44a55984c8b0865` and source commit `70533b1a1698e4189fadaaca10571617a9a70299`; its sizes and digests match the earlier comparison against `041ac4ce`. Cargo's raw output changed from 7,731,929 to 7,735,142 bytes (SHA-256 `f070587d3ad4b6eb03be3ccf8035294142eb5856453bac1ff38b3842a310207e` to `dabc6399456418b13bb0ff6c106bf9139e6b5ec22210a328f62e51e6b168a5ae`). Running the same `wasm-bindgen --target web` on both raw files produced bound wasm of 6,488,053 to 6,489,754 bytes (SHA-256 `f15256edc7449049815f55713c3d281c5bac737d756e4845ea6d29d519ece1ff` to `d731c1cc754854a6a3d45c15c0bf4de28fcabdc2be62c9ab8efe3888988d7e80`), or 1,766,027 to 1,765,034 gzip bytes. Of the 1,701 bound-byte increase, the name section adds 2,892 bytes as types move to a new defining-crate path and saved-view methods become application adapters; the code section shrinks 1,191 bytes, the type section shrinks 12, and the function section adds 12. Import, export, element and data indices also change without changing those sections' lengths. This is a compiler layout change from the data extraction, not a wire-format change; native serializer parity tests cover representative JSON values.

Phase 13 measures ten tracked v30 CommonJS tools at `041ac4ce05a8b1491bc8a9a33ac7ba4cab32cdee` on 2026-11-28: 2,174 lines and 134,871 raw source bytes. Their ten checked templates at `1060432b71e7c2ac13338cec678d240fa82c6367` on 2026-11-29 have 2,481 lines and 161,411 raw source bytes, an increase of 307 lines and 26,540 bytes; the hand-written DOM-free host declaration rendered into both projects adds a separate 10-line, 632-byte template. Rendered at that source commit and emitted by `tsc -p tsconfig.node.json`, the ten runnable `.cjs` files total 137,057 raw and 41,598 gzip bytes: `browser-killshot` 48,093/12,402, `browser-supplies` 25,761/8,520, `network-killshot` 21,297/6,354, `public-release` 6,229/2,310, `publish-arena` 7,636/2,810, `release-book` 4,354/1,736, `release-book.test` 4,622/1,442, `release-scope` 2,867/1,013, `release-scope.test` 3,472/1,209 and `settings.test` 12,726/3,802. Gzip figures use Python `gzip.compress` with zero modification time; emitted files exist only beneath `target/web-generated/node-js/tools/v30/`. No frozen game slot changed. With the same checkout, target and pinned nightly toolchain, Cargo's `arena.wasm` was 45,676,145 bytes at base and 45,676,144 bytes at the source commit, with SHA-256 `cc7d893d72e109c29ee2d2c5d671a80dfc6f28c962496a554d8e595bc73e5f39` and `5a496b42f30a6d3bcc03341e76c8a328556bfbe22af97aff88e806a17c3e7a79`. Running the same `wasm-bindgen --target web --no-typescript --out-name arena` on both produced byte-identical `arena_bg.wasm`: 44,333,085 bytes, SHA-256 `cf520327e337e816da358064acec1fb1afac75d4bd0a58403ae17b283f2dce28`.

The live host module's emitted `hosts.js` at the phase-13 source commit and at base is byte-identical on the pinned Node toolchain: 15,494 bytes, SHA-256 `ba82b818ebcb264f70c843f00859ec74101e02be314714dd944eda44de5940c5`. The contract is a hand-written declaration rendered from one source into both compiler projects; the owner checks its callable signatures through type-only conformance aliases, which emit no JavaScript.
Phase 9 measures seven templates at 2,032 source lines on `08c8c738f70a7fdab5e0cf0902a194d4df635108` (2026-11-29), compared with 1,789 script lines in the replaced surfaces at `041ac4ce`. Compiler-emitted modules measure `hub.js` 20,188 raw/5,588 gzip bytes, Arena `landing.js` 1,373/527, League `landing.js` 11,839/3,362, Heap `index.js` 21,510/5,725, `bench.js` 13,206/3,738 and `spike.js` 4,200/1,455, and Layer `index.js` 14,845/4,177: 87,161 raw and 24,572 gzip bytes in total. These are emitted-source measurements, not a browser performance claim. The Julibrot oracle's 314 inline lines account for the difference from the earlier eight-surface row and remain outside this conversion. On the current Linux base `adf713f2a3e12639bf72ce4da6970818d5469bae`, the generator's normal/build dependency closure has 44 distinct packages; the light-boundary conversion has 46, with no `wgpu`, `wgpu-core`, `naga`, `winit` or `ember-engine` in either. An earlier application-linked conversion measured 91 against its then-base of 33 packages at `041ac4ce`; those figures are not a like-for-like comparison with this updated base. Built on one checkout path, target directory and pinned toolchain with one combined release command, raw Heap wasm measures 5,797,178 bytes with SHA-256 `cce2812674bb97e81dd4ad15196ded8dbfb45c98ad34c8ff75221e9324d53014` at the current base and 5,804,729 bytes with `e984027673ada80b511d3502b650109be5e9425ca575ea887641bf9dc865e647` at the converted source; Layer measures 5,254,501 bytes with `22bc3cb92e7212b1892903ce86a454b0c0302fa6d73d2aba7529f04ef86b41d9` and 5,257,382 with `473382b12f9c36b578c29381b110d48d8815fc62ffd497a95fee1e7bded89311` respectively; Julibrot measures 7,735,142 bytes with `dabc6399456418b13bb0ff6c106bf9139e6b5ec22210a328f62e51e6b168a5ae` and 7,742,249 with `adcf42817e454f5dd534955039e730525a428e5f4e0e40e5f0752ae67114006b` respectively. The cold wall of adding Heap and Layer wasm builds to continuous integration remains unmeasured. Restoring 22 fixed text fields to borrowed static strings removed avoidable owned-string conversions and per-frame or per-batch clones; nine target-sized count fields remain 32-bit with checked conversions because the derive rejects target-dependent integers. Moving data and pure arithmetic across crate boundaries and workspace feature unification can also affect code layout; no claim about the exact source of every wasm byte follows from the sizes alone. Generated declaration goldens, native report tests, catalog schema, no-inline and scoped publication checks passed. Browser and public-network checks remain open.

Phase 10 at `95d74b52c3ad821868fafe127c2dc00d43d43300` passed the workspace build, 2,552 workspace tests with zero failures and 31 ignored, workspace Clippy, and all fifteen deploy suites (1,490/1,490): syntax 148, workflows 46, rulesets 9, publish-host 103, host-pids 16, host-kings 50, host-prebuilt 65, ship-host 122, host-timer 28, republish-host 22, pages 332, ssh-deploys 55, watchdog 14, changelog 410 and TypeScript 70. The README gate and the three emitted League Node suites passed; the TypeScript run includes 237 passing emitted Node tests and two intentional skips, and the separate League run passed 26/26. The ten browser harnesses enter the DOM-enabled Node project; nine nonbrowser tools enter the general ES2022-only Node project. A source-only check serialized all 250 page callbacks and found no free reference outside the page globals and each callback's own scope. Browser, private-server, public-network, GPU, FFmpeg and Windows PowerShell runs were not made.

Against combined base `95e1f8c7f70d675bf37b66068b1d4fe580e4dff9`, the Linux normal/build package closure of `ember-webgen` grows from 46 to 47 unique packages with `league-bridge` at `95d74b52c3ad821868fafe127c2dc00d43d43300`; the League application and native device stack remain outside it. From the same checkout path, target and pinned toolchain, the standalone League release wasm changes from 15,942,401 bytes (SHA-256 `bf32a8bfee1c8b7c02edbc17f6751b7a061b712934329035e8018266f19b4736`) to 15,942,882 bytes (SHA-256 `a7bab945bd6088f272df6d5a379552c4eab57893ecbe53a7e90365b4557f9b75`), an increase of 481 bytes. A combined release build of all nine web packages at `95d74b52c3ad821868fafe127c2dc00d43d43300` emits a 16,057,320-byte League wasm (SHA-256 `672b590879cdd3d54996f7f0e5b1abda9816b98d793d39e90b91b64fa3f7bffa`); its unified feature set makes that output a separate measurement from the standalone comparison. These are byte measurements, not browser performance or wire-behavior claims.

Phase 10 Node16 module sizes (raw/gzip bytes, `gzip -n`) compare the original scripts at `95e1f8c7f70d675bf37b66068b1d4fe580e4dff9` with the emitted modules on `95d74b52c3ad821868fafe127c2dc00d43d43300`. The generated `browser-types.cjs` helper has no base file. The server compatibility suite was CommonJS at base and emits an ES module now:

|Module|Base raw|Base gzip|Emitted raw|Emitted gzip|
|------|-------:|--------:|----------:|-----------:|
|`bindings-smoke.cjs`|14,875|5,232|15,981|5,124|
|`browser-types.cjs`|—|—|77|97|
|`browser.cjs`|19,641|6,669|23,980|7,145|
|`combat-gallery.cjs`|12,857|4,989|13,789|4,997|
|`deployment.test.cjs`|7,722|2,585|9,527|2,908|
|`draft-race.cjs`|14,967|4,424|17,106|4,669|
|`landing-publish.test.cjs`|14,591|4,301|15,483|4,411|
|`landing-smoke.cjs`|16,292|5,400|17,988|5,547|
|`preview.cjs`|4,422|1,958|5,744|2,104|
|`prove-landing.cjs`|10,596|3,916|11,674|3,901|
|`prove-live.cjs`|8,029|2,915|10,232|3,273|
|`public-smoke.cjs`|15,132|5,084|17,867|5,340|
|`publish-host.cjs`|4,640|2,014|5,778|2,168|
|`publish-landing.cjs`|13,973|4,633|15,293|4,725|
|`publish.cjs`|15,118|5,180|17,193|5,250|
|`server-compatibility.test.mjs`|4,506|1,631|5,240|1,729|
|`trailer-gameplay.cjs`|18,251|6,269|19,704|6,226|
|`ui-v2-smoke.cjs`|19,122|5,765|21,062|5,945|
|`ui-v3-smoke.cjs`|12,943|4,232|14,225|4,351|
|`visual-v4.cjs`|17,709|6,436|19,159|6,551|

Phase 14 was measured on 2026-11-30 at source commit `5a6be807eb053fbd7a7812ad982e7d6893370718` against `728df0095898b5987422632a403b5a7697ad5466`. The 13 original tool files measured 3,244 lines and 197,938 raw bytes, and the generated asset source measured 33 lines and 1,027 bytes. Their checked templates measure 3,806 lines and 237,746 bytes, plus a 34-line, 1,114-byte asset template. The 13 emitted CommonJS tools measure 218,904 raw and 59,000 gzip bytes; the emitted voice module measures 1,061 raw and 440 gzip bytes. Together they measure 219,965 raw and 59,440 gzip bytes against 198,965 raw and 59,407 gzip bytes for the 14 originals: 21,000 more raw and 33 more gzip bytes. Files were compressed independently by Python `gzip.compress` at level 9 with modification time zero. The browser drivers compile in the DOM project while the general Node project remains DOM-free. The 181-case settings suite, generated-asset equality, historical public-verifier fixture and publisher preservation checks pass; real browser, private-network and publication runs remain open. The match driver asserts that Escape takes the fullscreen-exit rung in both menu phases. Its entry-window press follows confirmed lock and two animation frames, must occur before the 500 ms bound, and stays held through sampled packets; real browser proof remains open. The passive match observer still records malformed state frames for its written failure path, and outbound client JSON remains an `unknown[]` record so primitive messages are not discarded. Rust reads settings as loose JSON, while the `ViewmodelRig` map fields remain locally described because the generator cannot represent them or depend on the Arena application crate.

Each Stage 1 phase ends with `git diff --check`, LF/UTF-8 and forbidden-token scans, the TypeScript source-AST gate, relevant `deploy/tests` suites and current-tree file/line/byte counts; “no naked JS” becomes true only when every editable shipped script is compiler output, while “no naked TS” always carries the declared legacy-template exception.

### Stage 2: selective Rust ownership

Stage 2 is not a second repository-wide rewrite: each candidate below is one separately measured lane, admitted first when it speaks a protocol or owns state transitions, validation or duplicated state, and admitted only when the resulting wasm/page size, startup cost, browser API surface and maintenance result beat the Stage 1 template.

|Candidate surface|Stage 1 input|Why and when behavior should move|
|-----------------|------------:|---------------------------------|
|Hosts plus loader|6 JavaScript files/3,721 lines at `1b620127`, now 6 templates/4,423 lines|First candidate because it owns loader phases, event lowering, catalog/book validation and browser/Node state transitions; retain only generated adapters once the loader ABI is stable|
|Fire current|2 files/535 lines|Move only state duplicated outside the socket-owning wasm; keep garage and presentation DOM in templates if the wasm boundary already owns the protocol|
|Kings current|1 inline block/517 lines|High priority because the page speaks the socket protocol directly and owns message-driven state transitions|
|League current|1 file/1,155 lines|High priority because the page joins `C2S`, `S2C`, nested `Cmd` actions and UI state|
|Arena current|847 external-plus-inline lines|High priority where settings and network state cross the protocol; leave direct control and presentation DOM in templates until a measured defect justifies moving it|
|End Game current|6 files/800 lines|Move durable game, audio and transition state when Rust tests or reuse pay for it; leave DOM-only rendering last|
|what-is-this current|1 inline block/2,262 lines|Move progressive diagnostic and report state if it removes duplicated recovery logic; keep incidental diagnostic DOM in its template|
|Julibrot current|3 external files plus drive inline/1,290 lines|Move worker messages and computation state when a shared Rust model replaces runtime guards; presentation remains a template|
|Hub, landings and labs|8 surfaces/2,103 lines|These are predominantly DOM-only and therefore last or never unless catalog logic, reuse or a recurring correctness defect supplies a measured case|
|All tools|68 files/13,839 lines|Remain checked legacy templates indefinitely by default; extract only reusable protocol or state logic whose duplication or defect rate justifies a Rust owner|

## Sokol spike

The uncommitted spike temporarily attached a registration derive to the actual Fire `C2S` and `S2C` items, recorded input versus output direction and `serde(default)`, rendered both enums through Minijinja 2.24.0, and compiled one exhaustive consumer under the exact pedantic flags above with Node v24.20.0 and TypeScript 5.9.3.

The clean warm generator run took 4.1 s; its initial cold dependency/build run took 8.6 s; the successful TypeScript compile took 1.2 s.

The baseline output contained 20 discriminated variants in 27 lines and 1,239 bytes; because it contained only types, `tsc` emitted a 2-line, 63-byte module stub that should be omitted from the shipped graph.

Adding `S2C::Maintenance { reason: String }` in Rust, without editing the consumer, regenerated 21 variants in 28 lines and 1,280 bytes in 0.9 s; `tsc` then failed in 1.2 s with `TS2345` because `{ t: "maintenance"; reason: string }` reached the consumer's `never` assertion.

The first pedantic worker conversion also demonstrated the value and cost of the flags: `noPropertyAccessFromIndexSignature` rejected two dotted accesses on a `Record<string, unknown>` in 2.5 s, the corrected build passed, and the emitted worker grew from 848 to 1,299 bytes because it performs runtime narrowing.

The command `npx -y typescript@5.9.3 tsc` failed in 0.9 s before compilation because npm could not determine which executable to run; `npx -y --package typescript@5.9.3 tsc` succeeded, and no unpinned compiler was used.

All server-command wall times used by the spike sum to 20.1 s, excluding SSH and file-transfer overhead, comfortably below the 90-minute cap; the temporary tracked edits were restored and the spike remains only in ignored `target/ts-study-spike` on both machines.

## Risks

- A derive that silently accepts a Serde attribute it does not model can be more dangerous than handwritten types, so unsupported forms must be compile errors and serialized samples must test the mapping.
- TypeScript structural typing does not validate hostile JSON at runtime, so generated decoders are part of the boundary rather than an optional validation layer.
- Moving thousands of DOM and audio lines into wasm can increase wasm size, startup time and browser API surface even while emitted JavaScript shrinks.
- A deploy path that can still copy source-tree JavaScript can bypass the generator, so the assembly manifest and fresh staging directory are security boundaries.
- Frozen bytes and a repository-wide no-JavaScript slogan are incompatible; an unspoken exception would make the final gate dishonest.
- Apparent live-copy omissions and the Arena v0 rewrite can invalidate migration measurements unless the module graph and frozen manifest are executable checks; inspection during phase 6 established that End Game's tracked live-directory copy already shipped its full module closure.
- Browser and worker ambient libraries collide, while Node ESM and CommonJS choose output extensions from source suffixes; one catch-all TypeScript project will give misleading success.
- Tool automation can carry credentials or publish externally, so migration verification must use existing dry-run and fixture modes and must not turn a typecheck into a publication.

## Decisions

The staged path holds on the merits: mandatory Rust-generated declarations give Stage 1 its compile-time boundary guarantee without waiting for a behavior rewrite, while Stage 2 moves protocol and state-transition ownership into Rust only where correctness, reuse and measured delivery costs justify it; `.ts.j2`, `.mts.j2` and `.cts.j2` are the explicit indefinite legacy-template exception to “no naked TS.”

Wide integers use per-field `exact` or bounded `precise` declarations because identity and safely bounded magnitude are different engineering facts. Exact values are `bigint`, precise values are `number`, the generated manifest makes the choice auditable, and missing declarations fail generation. Each field records why identity matters or why its bound holds, and the declaration-changing commit repeats that justification for review. The current numeric JSON transport remains unchanged; only Arena's random game seed is presently produced across the full `u64` range and therefore leaves a concrete token-preserving or string-transport question open.

Every `tools/**` script migrates without retirement because a version-pinned smoke or publisher can be the only executable record of how its release was verified or published, so deleting it would delete evidence rather than merely remove old code; converting the 64 files assigned to phases 10–14 under one mechanical rule is cheaper than adjudicating 64 retirement cases, while any tool can still be retired later as a separate change with its own evidence and reason, and all 19 Node suites remain independent handwritten template tests rather than generated echoes of the product they test.

## Measurement commands

All commands ran from the worktree except the commands explicitly wrapped by the sanctioned sokol worker invocation.

```text
git ls-tree -r --name-only develop | grep -E '\.(js|mjs|cjs)$' | grep -v /pkg/ | wc -l
git ls-tree -r --name-only develop | grep -E '\.(js|mjs|cjs)$' | grep -v /pkg/ | xargs wc -l | tail -1
git ls-tree -r --name-only develop | rg '\.(js|mjs|cjs)$' | rg -v '/pkg/' | while read -r f; do wc -l "$f"; done
git grep -l '<script' develop -- '*.html' | sed 's/^develop://' | while read -r f; do awk 'inline block and line counter' "$f"; done
rg -n -B4 -A2 '"live": true' web/games.json
sed -n '1,620p' deploy/deploy-pages.sh
rg -n '^pub enum (C2S|S2C|Cmd)|#\[serde\(tag' crates/{arena,fire,kings,league}-core/src/proto.rs
wc -l crates/{arena,fire,kings,league}-core/src/proto.rs
git fetch --no-tags sokol lane/loader:refs/remotes/sokol/lane/loader
git rev-parse refs/remotes/sokol/lane/loader
git show sokol/lane/loader:crates/ember-loader/src/{phase,event,wasm}.rs
for path in crates/ember-loader/src/phase.rs crates/ember-loader/src/event.rs crates/ember-loader/src/wasm.rs; do git show "sokol/lane/loader:$path"; done | wc -l
git show sokol/lane/loader:web/loader.js | wc -lc
wc -l web/hosts.js web/loader.js deploy/check-hosts.mjs web/hosts.test.mjs web/loader.test.mjs deploy/check-hosts.test.mjs
rg -n '#\[serde\([^]]*(flatten|untagged|skip|rename\s*=)|^[[:space:]]+[A-Z][A-Za-z0-9_]*\([^)]*\),' crates/{arena,fire,kings,league}-core/src/proto.rs
nl -ba deploy/deploy-pages.sh | sed -n '245,380p'
nl -ba web/games/end-game/v12/main.js | sed -n '1,12p'
wc -l web/games/end-game/v12/{dialogue,castle-audio,castle-ui,voice-lines}.js
find web/games/end-game/v12 -maxdepth 1 -type f -printf '%f\n' | sort
rg -n -- '--no-typescript' CONTRIBUTING.md docs/hosts.md docs/julibrot/refactor-survey.md deploy/deploy-pages.sh
nl -ba deploy/tests/shims/wasm-bindgen | sed -n '1,80p'
npx -y --package typescript@5.9.3 tsc -p target/ts-study-spike/tsconfig.json
wc -lc target/ts-study-spike/out/protocol.ts target/ts-study-spike/js/out/protocol.js web/labs/julibrot/worker.js target/ts-study-spike/converted-worker.ts target/ts-study-spike/js/converted-worker.js
```

Upstream constraints checked for the feed comparison are the [`serde_reflection` feature and limitation list](https://docs.rs/serde-reflection/0.6.0/serde_reflection/#features-and-limitations) and the [wasm-bindgen CLI TypeScript flags](https://rustwasm.github.io/docs/wasm-bindgen/reference/cli.html).
