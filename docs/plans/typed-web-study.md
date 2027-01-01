# Typed web stages

Rust defines the data that crosses into a page or a tool. How much behaviour belongs in Rust is a separate question. A page can already detect an incompatible change in a generated type while its event handlers are still handwritten.

## The staged design

**Stage 1 puts editable scripts through the type checker.** Browser, worker and Node behaviour lives in strict TypeScript templates. Where it uses a Rust boundary, it compiles against the corresponding generated types. Rendering, staging the wasm declarations and compiling from the same source revision connects a change on the Rust side to the consumers before publication. Merely wrapping a handwritten copy of a protocol in a template would leave two definitions free to drift.

**Stage 2 moves behaviour selectively.** In the candidate design, Rust crates compiled into the game wasm, the loader wasm or a small tool binary would own protocol handling, state transitions and validation. Rust data would describe DOM elements, events and command bindings, and a small fixed set of generic templates would emit only imports, typed adapter calls, worker startup and Node entry points. The [admission test](#work-in-dependency-order) applies separately to each surface. There is no agreed first surface or fixed migration order.

**“No naked TS”** means no handwritten TypeScript outside the legacy behaviour templates (`.ts.j2`, `.mts.j2` and `.cts.j2`) and no handwritten boundary declarations. The existing declaration exception is [`web/hosts.contract.d.ts.j2`](#the-host-interface), which describes a JavaScript-owned interface and is checked against the live exports. Whether to retain that exception is open. The tracked-file check refuses bare TypeScript, including `.d.ts` files (`deploy/tests/test-typescript.sh:285–294`). Generated declarations and rendered compiler inputs live in staging.

The legacy-template exception is indefinite. Older editable pages and tools can stay at Stage 1. Version-specific publishers, captures and smokes can be the only executable descriptions of old interfaces, so the conversion retains them. Independent tests stay handwritten to avoid deriving the expected answer from the implementation under test.

**“No naked JS”** means every editable shipped script is `tsc` output from source checked against generated declarations. Stage 1 is complete only when this holds for every such script and the TypeScript rule holds with its stated exceptions. Generated wasm-bindgen glue and archived scripts have separate origins. Stage 1 cannot be declared complete until the [page entry question](#page-entry-and-retention) is settled for the four import-only bootstraps. The inline Julibrot oracle and League event attributes still put editable behaviour outside the compiler.

## Current surfaces

This is a source inventory at `3afa557f17b355630ccab5472b0253421c6c29d7`. “Assembly” means selection by `deploy/deploy-pages.sh:326–370,476–486,556–584`. The table describes implemented Stage 1 paths and their limits. The [publication plan](publish-labs-landings.md) calls for both game landings and all four Heap and Layer pages to enter the release archive. At the inventory revision they compile but fall outside assembly. Existing Rust game logic alone does not establish a Stage 2 adapter. The last column names possible work, without ranking it.

In this document, **G** means `crates/ember-webgen/src/lib.rs`. Exhaustiveness means an independently written consumer would fail to type-check on an added variant. It is scoped to the named union and direction. Where a script crosses no such union, importing an unrelated protocol would give no useful check.

|Surface and delivery|Boundary in use and independent exhaustiveness|Possible Stage 2 responsibility|
|---|---|---|
|Hosts and publication probe, browser module and separate Node tool|Catalog, book, mirror and host keys (G:279–303,548–582). No exhaustive game protocol. The shared callable interface is [handwritten](#the-host-interface).|Share validation and ranking only if browser and Node can use one implementation without multiplying startup costs.|
|Live loader, assembly|Generated events and catalog (G:304–320). The lists of allowed phases and statuses validate members but cannot catch an addition (`web/loader.ts.j2:259–270`). No exhaustive consumer of either union.|Consolidate event lowering and retry state with the Rust loader if that simplifies recovery.|
|Hub, assembly|Catalog, host book and four lobby row types (G:232–263). No exhaustive socket dispatch. Publication metadata and browser-local identity have separate producers (`web/hub.ts.j2:73–114,488–512`).|Reuse discovery or listing logic if it removes duplication.|
|Arena v31, assembly|Generated configuration, HUD snapshot, lobby and protocol types (G:452–503). The protocol alias checks neither direction exhaustively (`web/games/arena/v31/main.ts.j2:7–9`). Rumble has no injected types.|Settings and network state are candidates where the client and page interpret the same values.|
|Fire Racer v2, assembly|Race imports the protocol, lobby and loader types. Garage has no injected types (G:584–618). Only the independent test exhausts server messages (`web/games/fire/v2/fire.test.mts.j2:117–155`). The page alias does not exhaust either direction (`web/games/fire/v2/race.ts.j2:9–13`).|Look for duplicated lobby or launch state before moving garage DOM.|
|Four Kings v1, assembly|The page exhausts server tags, action kinds and phases, with maps for piece kinds and end reasons. The tag parser can still reject an unknown frame. Client sends are typed individually (G:343–386, `web/games/kings/v1/main.ts.j2:22–24,285–295,330–332,374–390,525–536,630,820–883`).|Socket-driven lobby transitions and validation.|
|League v4, assembly|The page exhausts generated `PhaseOutput` through a mapped table. Mapped field checks on generated roster and lobby records also catch added fields, including on `LobbyInfoOutput`. The [HTML handlers](#page-entry-and-retention) escape the check. Command checks exhaust local types without exhausting the Rust socket unions (G:422–450, `web/games/league/v4/ui.ts.j2:5–56,78–91,124–128,197–228`).|Give the JSON bridge a common owner for commands, bindings, data and HUD state. Decide how much of a malformed snapshot to reject.|
|End Game v12, assembly|Six modules. Main consumes loader events and selected wasm exports, with local state descriptions. No game socket union or exhaustive loader switch (G:620–664, `web/games/end-game/v12/main.ts.j2:1–44`).|Durable transitions or audio state if reuse or testability pays for the move.|
|What Is This v1, assembly|Generated report, host, loader and selected wasm types. Eight diagnostic stages, no game socket or independent exhaustive protocol consumer (G:388–420, `web/games/what-is-this/v1/main.ts.j2:1–23,63–67,257–264`).|Progressive failure and report recovery if duplicated across the boundary.|
|Julibrot control, drive and worker, assembly|DOM templates use owned wire descriptions. The worker uses wasm declarations and a local handshake, with no generated handshake union to exhaust (G:799–848, `web/labs/julibrot/worker.ts.j2:5–14,36–59`). The [whole-grid oracle](../../web/labs/julibrot/whole-grid-oracle.html) still has inline behaviour at line 16 and ships through the tracked lab copy (`deploy/deploy-pages.sh:421–477,939–953`).|Worker startup, message ownership and computation state. The oracle still needs a Stage 1 disposition.|
|Arena and League landings, outside full assembly|No injected Rust imports or protocol dispatch (G:265–277). League has [inline handlers](#page-entry-and-retention), reads local story data and has [separate preparation code](publish-labs-landings.md#replacing-league-preparation) (`web/games/league/landing.ts.j2:154–170,292`, `tools/league/publish-landing.cts.j2:142–161`).|Presentation can stay in page templates. Revisit shared story interpretation if a second reader appears.|
|Heap (index, bench, spike) and Layer, outside full assembly|Generated reports and wasm declarations, no exhaustive game protocol (G:1005–1052, `web/labs/heap/index.ts.j2:1–4`, `web/labs/layer/index.ts.j2:1–4`). Heap has an [integer transport gap](#wide-integers-and-json).|Report decoding if a common representation removes duplicated parsing.|
|Retained pages, assembly overlays|The progress helper and graphics bootstrap are typed separately, without injected protocol types (G:322–341). Historical page scripts are outside the conversion.|Only declared [care](#page-entry-and-retention) applies to these artifacts.|
|End Game tests and asset-side voice data|Independent Node tests and a compiler input checked against emitted data and the audio manifest. No protocol dispatch (G:666–699,1509–1514, `deploy/tests/test-typescript.sh:1625–1642`).|Keep independent expectations separate from product generation.|
|League tools|Selected socket messages and catalog data, no exhaustive protocol dispatch (G:1054–1260). The gallery uses generated `OnlineConfigInput` (`tools/league/combat-gallery.cts.j2:206`, `crates/league-bridge/src/lib.rs:8–26`). This does not type the whole page bridge.|Share reusable bridge records with the page.|
|Trailer and Arena v22–v25 tools|Selected live fields, browser callbacks and local historical packets, no exhaustive protocol dispatch (G:1262–1474, `tools/trailer/capture-gameplay.browser.ts.j2:1–4`, `tools/v24/network-smoke.cts.j2:8–24`).|Versioned fixture data if the old acceptance rules can be preserved.|
|Arena v28–v29 tools|Current declarations check selected fields of historical traffic, with a numeric JSON view. No exhaustive historical union (G:850–1003, `tools/v29/network-parkour.cts.j2:14–15`).|Historical descriptors checked against the corresponding releases.|
|Arena v30 tools|Local protocol 23 descriptions, selected supply, catalog, book and host interface types. No exhaustive historical union (G:290–303,701–797, `tools/v30/network-killshot.cts.j2:1–40`).|Share old packet definitions without changing the historical peer.|
|Arena v31 tools|Selected generated protocol, catalog, book and HUD types, no exhaustive protocol dispatch (G:1476–1507,1516–1643, `tools/v31/network-shotgun.cts.j2:16–43`).|Settings, rig data and reusable capture logic where a Rust reader exists.|

## From Rust to a checked script

### Data and ABI

A derive on the compiled item sees the selected Rust definition. A stand-alone source parser would have to reconstruct configuration, macro expansion and Serde semantics. The [boundary crate](../../crates/ember-boundary/README.md) describes the supported subset. The derive rejects unsupported representations rather than guessing at custom serialization (`crates/ember-boundary-derive/src/lib.rs:67–163,164–264,275–320,430–506`). The registration feeds combine protocol, bridge, loader, catalog and lab descriptions (G:2056–2107). Small data crates let the native generator consume a model without linking the corresponding graphics application. A separately described wire mirror still needs parity evidence against the actual serializer.

[`serde_reflection` 0.6.0](https://docs.rs/serde-reflection/0.6.0/serde_reflection/#features-and-limitations) lists `serde(tag = ...)` as unsupported and requires tracing each enum separately, with incomplete coverage reported as a trace error. All four protocols use internal tags for both message directions, as does League's nested `Cmd` (`crates/arena-core/src/proto.rs:425,527`, `crates/fire-core/src/proto.rs:167,224`, `crates/kings-core/src/proto.rs:280,344`, `crates/league-core/src/proto.rs:93,286,325`).

Rust input means data accepted on deserialization. Defaults can allow omission and optional input may be absent or null. Output describes serialized fields. An explicitly omitted optional value, such as a missing loader measurement, has no key. The generated views preserve that distinction and can intersect League's outer command tag with the inner action union (G:2275–2363, `crates/ember-webgen/tests/generation.rs:859–896`). The catalog supplies game IDs, while address-book keys constrain the server subset. The same models supply input schemas for games, servers and mirrors (G:1955–1980,2364–2392,2471–2496).

The loader illustrates the check on a hand-built JavaScript object. The wasm adapter and native test share a field visitor. It pairs values with camel-case keys, lowers byte counts to floating point and skips absent values. The test compares this output to the registered description (`crates/ember-loader/src/event.rs:79–108,163–187,214–259`, `crates/ember-loader/src/wasm.rs:27–39`).

Wasm-bindgen describes callable exports. It cannot describe the JSON inside a string or the properties constructed in a JavaScript value. The separate [staging script](../../deploy/stage-wasm-types.sh) selects packages and copies declaration pairs for the projects that consume them (lines 21–33,91–114). An import of a selected export can avoid an unrelated unsafe initializer type. That says nothing about the runtime namespace loaded from a computed URL.

### Generation and compilation

The release assembler calls the native generator with the source identity and stages the wasm declarations before compilation (`deploy/deploy-pages.sh:256–327`). This puts generation on the artifact path without making a crate's own build script depend on the crate it is compiling. A workspace `xtask` runs at compile time only if every build, test and deploy caller invokes it. Checking in its output would allow a commit to change Rust and leave stale declarations behind.

The generator uses strict Minijinja for declarations and passes behaviour source through unchanged. It rejects template constructs, validates registered names and prepends the registered type imports outside the handwritten body. An empty import list is possible. The adjacent line map preserves diagnostics across the generated preamble (G:1790–1866,1982–2030,2109–2227).

Why wrap behaviour in templates when tracked `.ts` could undergo the same source checks? A single render path records provenance in one manifest. The body cannot omit imports required by its registration. One embedded registry gives the templates a stable, tested hash (G:1765–1782,1933–1944,2155–2165, `crates/ember-webgen/tests/generation.rs:43–49,798–805`). A stray compiler invocation has no bare source to accept outside that path.

The web and shader generators both embed templates, pin Minijinja 2.24.0 and use strict undefined handling (G:19–22,2110–2111, `crates/ember-webgen/Cargo.toml:22`, `crates/ember-shader/Cargo.toml:11`, `crates/ember-shader/src/runtime.rs:13,1098–1099`). Deterministic output, hashes and exact-byte comparisons make sense in either domain. Shader layouts and validation cannot establish TypeScript compatibility. That requires the script projects below and independent consumers.

Under `target/web-generated`, a source-specific directory holds generated files and their manifest. Fixed compiler roots are refreshed for stable project paths (G:1879–1953). Provenance covers the generated inputs. A previously emitted Node executable can still be stale. The pinned tools are Node 24.20.0, npm 11.19.0 and TypeScript 5.9.3 (`package.json:4–16`). The four projects separate incompatible ambient libraries.

|Project|Compiler input → output|Reason|
|---|---|---|
|`tsconfig.web.json:2–32`|`ts` → `js`|ES2022 modules with DOM libraries, strict null and indexed access, exact optional properties, no emit on errors.|
|`tsconfig.worker.json:2–8`|`worker-ts` → `worker-js`|WebWorker globals without the page DOM.|
|`tsconfig.node.json:2–29`|`node-ts` → `node-js`|Node16 resolution with ES2022 and Node declarations. The source suffix selects ESM or CommonJS.|
|`tsconfig.node-browser.json:2–24`|Same Node roots|Selected browser drivers also need DOM declarations for code evaluated in the page.|

The TypeScript suite compiles all four (`deploy/tests/test-typescript.sh:1620–1623`). The site assembler compiles the browser and worker projects and copies named outputs after live source copying. It checks stamps and module references (`deploy/deploy-pages.sh:326–370,476–486,985–1066`). The Pages workflow rebuilds the Node host probe separately and runs it against the extracted site (`.github/workflows/pages.yml:89–109`). A successful compile alone establishes neither selection for publication nor behaviour in a browser.

### What detects drift

1. A changed registered union reaches its consumers through regeneration. A missing case fails `tsc` when an independent switch passes the remainder to `never`, or when an independent mapped table lacks a required key. An alias, selected fields, or an array of allowed members can still compile after an addition. A removed or renamed field can break a direct use even without exhaustive dispatch.
2. The generated [consumer](../../crates/ember-webgen/templates/exhaustive-consumer.ts.j2) (lines 1–17) exercises the declaration and switch together. Its cases grow with its input. The [negative fixture](../../deploy/tests/fixtures/missing-variant.ts.j2) (lines 2–17) deliberately omits a case and the suite expects compilation to fail (`deploy/tests/test-typescript.sh:1584–1616`). Neither supplies independent dispatch for every script.
3. Rust tests pin rendered bytes and registered union counts, validate the real catalog and check generated files, imports and maps (`crates/ember-webgen/tests/generation.rs:43–163,759–857`). Protocol sample tests compare counts and serialized tags to descriptors (`crates/{arena,fire,kings,league}-core/src/proto.rs` at lines 789–800, 342–353, 468–479 and 441–452 respectively). These catch additional drift even where a template need not change.
4. TypeScript cannot validate received data. The design calls for untrusted JSON, messages, caught errors and loose wasm values to enter as `unknown` and pass a decoder or a local guard, as in `web/games/kings/v1/main.ts.j2:285–328`. There is no universal generated decoder. Historical tools sometimes assert selected fields after only the old checks, for example `tools/v29/browser-harbor.cts.j2:365–375`. Stronger guards could reject previously accepted fixtures.

A required DOM node can be missing or have the wrong element class. Kings checks a supplied constructor and League checks the type associated with the element ID. Optional queries stay nullable, and handlers narrow the target before reading element properties (`web/games/kings/v1/main.ts.j2:93–114,355`, `web/games/league/v4/ui.ts.j2:259–298,671`). Index-signature fields use brackets (`tsconfig.web.json:9–14`). A narrow interface for a vendor API keeps the unchecked surface local.

### Limits of source checks

Strict TypeScript still allows explicit `any` and Bundler resolution accepts some paths browsers cannot load. The [TypeScript suite](../../deploy/tests/test-typescript.sh) adds checks for unsafe declaration uses, emitted import extensions, captured values in separate browser callback modules, explicit `any`, `@ts-ignore`, `@ts-expect-error`, double assertions through `unknown` and narrowing of computed imports (lines 684–779,871–945,1089–1146). The [WebGL2 design](../webgl2-design.md#repository-wide-check-design) owns the direct GPU API checks. These are source checks with defined syntax and input sets.

For wasm declarations the scan follows selected exports, overloads and referenced declarations. Unresolved references may be ambient. An unresolved direct selection falls back to the whole file, as do imports that expose the namespace. The scan includes augmentations and rejects explicit `any` along the observed paths (`deploy/tests/test-typescript.sh:559–785,1094–1146`). The [End Game check](../../deploy/tests/test-typescript.sh) follows literal sibling imports and re-exports from main across exactly six emitted modules. Computed imports such as its loader hand-off need separate evidence (lines 1752–1794).

Production scanning excludes declaration files and test suffixes. Tests get a separate literal-require check (lines 1172–1242). Inline HTML, callbacks nested in Node drivers and implicit `any` from unannotated parses need separate treatment. The tracked-file check looks for named JavaScript twins and requires at least one match in broad historical path classes (lines 296–409). That last condition cannot establish an exact archive inventory.

The emitted Node suites run by explicit path, with a separate VM-module list for settings (lines 1801–1850). Whether every independent suite is included and actually runs is a test-coverage question. Rendering the right revision and forwarding arguments, environment and exit status to an operator's tool is a different problem.

A checked driver can still serve an incomplete page. The compiler writes to `target/web-generated/js` (`tsconfig.web.json:29–32`). The [v31 match](../../tools/v31/README.md), [trailer capture and look probe](../../tools/trailer/README.md) and [League preview](../../tools/league/README.md) serve files from `web`, without the assembly step that places the emitted modules. A clean checkout plus compilation leaves module requests pointing at missing files (`tools/v31/browser-killshot.cts.j2:119–144`, `tools/trailer/capture-gameplay.cts.j2:235–255`, `tools/trailer/probe-look.cts.j2:57–72`, `tools/league/preview.cts.j2:11–14,25–32`). Should these drivers serve assembled pages with fixture-specific responses, or resolve compiler outputs separately and verify that the served graph agrees with assembly?

### Page entry and retention

The HTML check counts script tags and compares one exact script line in ten shells (`deploy/tests/test-typescript.sh:411–436`). Kings v1, League v4, Arena v31 and What Is This v1 admit one inline module import each. The hub, Julibrot drive, three Heap pages and Layer use external scripts. The check omits Fire v2, End Game v12, the Julibrot control page, both game landings and the whole-grid oracle.

Assembly rewrites the four module cache keys (`deploy/deploy-pages.sh:985–1001`). Do these four inline imports of compiled modules satisfy the “no naked JS” rule, or must the shells use external module tags? Keeping the imports preserves the current startup path. Switching to external tags removes a class of inline script, but needs equivalent stamp and startup evidence.

A matching script line says nothing about event attributes. League v4 handles image errors, image loads and a lobby reload in HTML (`web/games/league/v4/index.html:27,159`). Its typed template also constructs two image error handlers inside markup strings (`ui.ts.j2:1257,1293`). The landing has image error handlers too (`web/games/league/index.html:60,74,88,102,116,124`). TypeScript sees a string or no input at all. These behaviours are distinct from the import-only bootstraps. The [landing plan](publish-labs-landings.md#cards-play-and-join) proposes moving the landing's handlers into the checked template with fallback for images that settle before the module runs. The live game's handlers still need their own treatment.

[Versioning](../versioning.md#series-and-crates) owns the on-ice rule. Arena v0 is retained from the seed (`deploy/deploy-pages.sh:38`, `deploy/cared-pages.txt:1`). Pong v1 can be materialized from `e7b85e8` if the seed lacks its HTML (`deploy/deploy-pages.sh:112–113,548–553`). Regenerating frozen pages changes the published bytes and requires historical sources that can be missing. The survey tree at `0cc4387ba2b77123f675ced7b83774e54cfe81a4` lacked Arena v1–v6 under `web/games/arena`. The v3–v6 pages were subsequently restored (`92ec1dc61bd9b2daf6999b35a3fdd962785cc7bf`, `deploy/cared-pages.txt:2–5`).

The [counted download](download-progress.md#the-edit-and-the-helper) changes how the same bytes reach the existing initializer. The [retained graphics bootstrap](../webgl2-design.md#retained-page-care) is compiler output inserted before existing scripts for admitted versions, under a specific exception for backend selection. An unadmitted version keeps its original graphics behaviour. Assembly applies and checks declared care separately (`deploy/deploy-pages.sh:556–584,640–701,1185–1363`). This preserves the archived bundle and glue without requiring byte identity of the entire presented page. The care exception permits no new untyped inline behaviour.

### The host interface

The browser implementation owns the callable interface used by a historical Node publisher. One DOM-free declaration template describes it for both projects (`web/hosts.contract.d.ts.j2:1–10`, G:290–303). The live module checks assignability, equality of the merge parameters and inclusion of the probe option keys (`web/hosts.ts.j2:614–620`). This models JavaScript functions. Repeating the Rust host-book records by hand would instead create a second authority for wire data.

The shared template describes `mergeBook` and `probeHost` for the v30 tool (`tools/v30/release-book.cts.j2:53–73`). The publication probe declares a separate four-function view and checks callability on import (`deploy/check-hosts.mts.j2:105–110,468–481`). That check cannot confirm parameter or return types at runtime.

Should this template form remain for JavaScript-owned interfaces with conformance checks, or should the compiler derive the interface from the implementation? The former isolates Node from browser globals. The latter could remove handwritten duplication if it can keep the public surface DOM-free. The current declaration is outside the production source scan.

### Wide integers and JSON

The [per-field representation rule](../../crates/ember-boundary/README.md#wide-integers) distinguishes exact identity from bounded magnitude. The choice changes the declaration and manifest. It cannot recover bits after a JavaScript number conversion.

Arena uses the full hash result as a seed (`crates/arena-server/src/lib.rs:987–990,1117`, `crates/arena-core/src/proto.rs:579–580`). Heap has three exact hashes (`crates/labs/heap/boundary/src/signature.rs:9–18`) and ordinary JSON parsing and display (`web/labs/heap/index.ts.j2:35,383`). A token-preserving parser could retain the numeric wire format, but the display path would also have to handle `bigint` because plain `JSON.stringify` cannot serialize it. Decimal strings avoid that intermediate conversion at the cost of a wire and consumer migration. The [publication plan](publish-labs-landings.md#exact-results) proposes requiring lossless display of exposed Heap hashes. Which representation should each producer and its existing readers share?

Some exact fields fit today. Arena masks the projectile tick to 40 bits and the ID fits 52 bits, with reuse after about 581 years at 60 Hz (`crates/arena-core/src/proto.rs:393–398`). A tick counter at 60 Hz would take about 4.76 million years to cross the safe integer limit. The historical [number view](../../tools/arena-wire-number-view.cts.j2) (lines 1–10) models ordinary JSON parsing. It supplies no general identity guarantee.

## Work in dependency order

1. Establish the remaining Stage 1 coverage. Account for the inline oracle and League event attributes, missing independent consumers, declared source-check exclusions and the actual emitted tests. Distinguish a missing script check from a protocol used only inside wasm. Keep real browser, network and publication evidence separate from local fixtures.
2. Resolve representation and ownership before tightening acceptance. Which historical packet shapes need their own versioned Rust description? Which loose JSON interfaces should acquire a Rust producer, and which belong to the page or tool? Choose between retaining permissive parsing and deliberately narrowing accepted input with compatibility evidence. The [backlog](backlog.md#platform-web-deploy) names the individual boundaries.
3. Admit a surface to Stage 2 only if the result beats its Stage 1 template on delivered size (wasm and page together), startup cost, browser API surface and maintenance cost. Does it remove duplicated validation or state, reduce recurring defects, or permit reuse and independent tests? Compare raw and gzip bytes for each emitted module and for wasm before and after the change under comparable builds. The delivery budget allows zero runtime bytes for type generation and no helper or bundler runtime for adapters. Measure guards and adapters explicitly. Wasm growth and total page growth must each stay within a separately approved budget. The thresholds remain open. Until the proposal meets the bar, keep the template.

The original ranking was a recommendation. It proposed starting with hosts and the loader once the loader ABI stabilizes. Together they own phases, event lowering, catalog and book validation and state transitions across the browser and Node. It put the hub, landings and predominantly DOM-based lab pages last or never. Moving presentation alone can add startup cost and browser bindings with little gain. Shared catalog logic, reuse or recurring defects could justify reconsideration.

[Pending](../../CHANGELOG.md#pending) holds unreleased change records. The following evidence informs those trade-offs.

## Measurement evidence

These observations belong to the indicated builds. A missing measurement date means it was not recorded. A cited conversion commit identifies the code when known, and does not establish a measurement date. The original measurements have not been repeated for the current inventory. Compare raw and compressed modules separately from Cargo wasm and the bound wasm actually transferred. None of these sizes measures time to play.

### Scale of the original problem

At `0cc4387b` (measurement date unknown), the survey counted 127 tracked scripts outside `/pkg/`, totalling 28,203 newlines by `wc -l`. The loader and its suite at `d19f70c9` added two files and 1,222 lines to that comparison, for 129 files and 29,425 lines. Counting the module alone had produced a misleading 128-file baseline. Of the original 68 tools and 13,839 lines, four End Game tests accounted for 511 lines. This scale explains the value of checking contracts before rewriting behaviour.

<details>
<summary>Original script and HTML measurements</summary>

|Role|Exhaustive paths or path classes|Files|Lines|
|----|--------------------------------|----:|----:|
|Live page source|`web/hosts.js`, Arena v31 `settings.js`, End Game v12 `castle-audio.js`, `castle-ui.js`, `dialogue.js`, `main.js`, `quality.js`, `voice-lines.js`, Fire v2 `garage.js`, `race.js`, League v4 `ui.js`|11|3,449|
|On-ice page source|Arena v28–v30 `settings.js`, all 34 End Game v1–v11 scripts, League v2–v3 `ui.js`|39|7,561|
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

The 39 on-ice external scripts break down as Arena v28–v30 at 3 files and 1,137 lines, End Game v1–v11 at 34 files and 4,651 lines, and League v2–v3 at 2 files and 1,773 lines.

The test counts refer to different revisions. On 2027-01-01, counting newline characters in tracked Node test sources under `tools`, `web` and `deploy` reproduced 19 suites and 3,384 lines at `0cc4387b` and 20 suites and 4,202 lines at `1b620127`. The loader suite has 694 lines at `d19f70c9` and 818 at `1b620127`. The older two-file increment includes 528 lines of loader implementation. These counts describe the inputs to conversion, independent of today's emitted suite list.

At `d19f70c9` the four `crates/*-core/src/proto.rs` inputs total 3,252 lines (Arena 1,357, Fire 521, Kings 883, League 491). The loader's `phase.rs`, `event.rs` and `wasm.rs` under `crates/ember-loader/src` total 1,028. The later League input has 589 lines at `041ac4ce`. These newline counts were reproduced from the pinned sources on 2027-01-01. The original measurement dates are unknown.

The 68 files under `tools/**`, tests included, break down as `end-game` 4/511, `league` 19/3,808, `trailer` 5/832, `v22` 1/144, `v23` 1/214, `v24` 2/477, `v25` 2/607, `v28` 3/746, `v29` 8/1,753, `v30` 10/2,170 and `v31` 13/2,577, where each pair is files/lines.

The same survey found 37 pages with 51 inline blocks, 19,295 HTML newlines and 12,842 lines of script. The then-current copy set contained 10 external files with 4,317 lines and six HTML pages with 3,814 inline lines. Those six pages accounted for seven blocks in 4,862 HTML lines. The historical group had 27 pages, 40 blocks and 7,798 inline lines in 12,947 HTML lines. Arena v0 counted in both groups. The five developer lab pages contributed five blocks and 1,248 inline lines in 1,566 HTML lines. Fire v1 lacked a final newline. The counts below are per file.

The copy count is specific to `0cc4387b` (`deploy/deploy-pages.sh:268–348`). End Game v12 listed only `main.js` and `quality.js` there, although `web/games/end-game/v12/main.js:1–5` also imported dialogue, castle audio, castle UI and voice lines. By `aa4d344e`, before conversion, the assembler copied the tracked directory including all six modules and eleven WAV files (the original ambience and ten more) (`deploy/deploy-pages.sh:366–417,423–424` at that revision). The [current check](#limits-of-source-checks) follows the emitted imports.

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

</details>

### What the compiler catches

The preliminary Fire experiment was uncommitted and has no recorded measurement date. It derived input and output descriptions from Fire's two protocol enums, including defaulted fields. With Minijinja 2.24.0, Node 24.20.0 and TypeScript 5.9.3, the cold dependency build took 8.6 s, warm generation 4.1 s and successful compilation 1.2 s. Twenty variants gave 27 lines and 1,239 bytes, with a two-line, 63-byte emitted stub. Adding `S2C::Maintenance` regenerated 21 variants in 28 lines and 1,280 bytes in 0.9 s. The unchanged exhaustive consumer failed at its `never` assertion with TS2345 in 1.2 s.

In the same preliminary work, two dotted index-signature accesses in the Julibrot worker failed compilation in 2.5 s. The corrected 24-line worker grew from 848 to 1,299 bytes in 34 emitted lines (+53.2%) with runtime narrowing. The later production comparison below includes more checks.

### Page and loader costs

|Surface|Measurement context|Result|
|---|---|---|
|Hosts, loader and host probe|Base `1b620127`, conversion `7d5b4692`, `45e0a3ff`, `1e289ef6`, `9ab9cb91`. Exact measuring revision and date missing.|Six sources including tests went from 3,721 to a reported 4,511 lines (+422 production, +368 tests). A second estimate gives 4,423 without comparable provenance. Use the module bytes below for comparison.|
|Fire|Baseline `cc614f4a529f52d50bb78f0c4365bc49e8661063`, date missing. Conversion `d1c679a9af0d8308bf5b35b9392270c3de6799fb`, `24dec0cf4be5783fc8004be9081c327d0e343372`, `f8778f580c465a4a1c14c4a3885b72c07997602b`, `a89dc0cfd8e16c0749d171e4494fe3f49ae49481`, `74fb87c31e31ee8415848ce611bf4703d3cd3a75`.|Two source modules totalled 535 lines and the protocol 615. No paired emitted size recorded here.|
|Kings|Conversion `f93ba07`, `6029a92`, date and precise measuring revision missing|517 nonblank inline lines became 961 template lines. Excluding 44 and 24 comment lines respectively gives a delta of 464. The original was 24,408 raw and 7,795 gzip bytes. The original comparison reported identical wasm, with no digest or final module size recorded here.|
|League|`041ac4ce` to `9674cc28`, date missing|1,202 lines to 1,538. The source `ui.js` measured 60,068 raw and 18,803 gzip bytes. With guards for the Rust fixtures the emitted module measured 75,690 raw and 21,058 gzip bytes. The League wasm release build at `041ac4ce` is 15,931,115 bytes with SHA-256 `03f4611aa71d2dc9bf468487353e0589330a0200abc35410bc7104d86d05e137`. The final build has the same size and digest. A staging browser exercised the League conversion based on `041ac4ce` before combination with the v30 changes. The exact browser run revision and date are missing.|
|End Game|`aa4d344e`, conversion `9477b00c`, `1fc2c6eb`, `df46e9c4`, `789f16da`. Exact assembly revision and date missing.|Six sources went from 821 to 1,268 lines. Tests went from four suites and 511 lines to five and 961. Runtime guards concentrate the byte cost in main.|

<details>
<summary>Module comparisons, wasm digests and build conditions</summary>

The host and loader comparison also recorded individual guard costs (measuring revision and date missing). Raw cost was the UTF-8 span of the emitted top-level function from its TypeScript `getStart` through the following newline. The gzip delta compared the module with and without that span using `gzip -9 -n -c`. These marginal costs need not add up to the total compressed change.

|Guard|Boundary action|Raw bytes|Gzip bytes|
|-----|---------------|--------:|---------:|
|`eventFrom`|Drops an out-of-contract loader event before a page handler sees it.|843|161|
|`loaderRulesFrom`|Rejects an imported loader namespace without a callable `Loader`, or with a non-callable default export.|670|86|
|`gameGlueFrom`|Rejects imported game glue without a callable default export.|343|26|
|`hostsModuleFrom`|Rejects an emitted host-gate dependency missing one of its required callable exports.|595|143|

A separate served Arena v31 observation recorded 34,402,374 bytes of gzip content length for a 44,337,809-byte decoded bundle. Its date and build are unknown. This illustrates why an encoded length makes a poor denominator for decoded progress.

The original and emitted sizes are `hosts.js` 24,069 to 15,494 raw bytes and 8,781 to 4,235 gzip bytes, `loader.js` 21,259 to 18,145 raw and 7,228 to 4,788 gzip, and `check-hosts.mjs` 18,048 to 11,778 raw and 6,714 to 3,583 gzip.

Arena v31 sizes were measured on 2026-11-29 at combined-tree source commit `e9093e6cb4bebb7cf9b21e5e94ab1c5063525149` against original Arena base `041ac4ce05a8b1491bc8a9a33ac7ba4cab32cdee`, using gzip with mtime zero. The old external settings file to emitted `settings.js` is 32,301 to 36,749 raw bytes and 9,952 to 9,905 gzip. The old inline rumble body to emitted `rumble.js` is 1,935 to 877 raw and 976 to 454 gzip. The old inline page module body to emitted `main.js` is 18,156 to 15,418 raw and 6,400 to 4,659 gzip. These three script bodies total 52,392 to 53,044 raw (+652) and 17,328 to 15,018 gzip (-2,310). The Cargo Arena wasm is 45,676,145 to 45,676,016 raw and 34,776,671 to 34,774,359 gzip. Its SHA-256 changes from `cc7d893d72e109c29ee2d2c5d671a80dfc6f28c962496a554d8e595bc73e5f39` to `9b10d786d1284992b1a9ec5620a9e64742022787dab11b72ea620386339cb805`. The wasm-bindgen `arena_bg.wasm` is 44,333,085 to 44,332,553 raw and 34,515,247 to 34,517,359 gzip, with SHA-256 `cf520327e337e816da358064acec1fb1afac75d4bd0a58403ae17b283f2dce28` to `c6e2a2b9669ed8b58f73bec16111e15477ad21c86b57bacc3f40882a25d184e7`.

End Game emitted sizes, measured on a real prebuilt Pages assembly against the `aa4d344e` sources they replace, are `main.js` 32,931 to 44,079 raw bytes and 9,946 to 11,209 gzip bytes, `dialogue.js` 6,693 to 7,672 raw and 2,153 to 1,955 gzip, `castle-audio.js` 1,956 to 2,458 raw and 758 to 751 gzip, `castle-ui.js` 2,076 to 2,190 raw and 852 to 835 gzip, `quality.js` 1,549 to 1,781 raw and 619 to 625 gzip, and `voice-lines.js` 1,027 to 1,061 raw and 475 to 455 gzip. Together they went from 46,232 to 59,241 raw, a 13,009-byte or 28.1% increase, and 14,803 to 15,830 gzip, a 1,027-byte or 6.9% increase. The prebuilt assembly preserved the wasm and glue with recorded digests `8ae20a76ad5cfe9c693d5123ef6865869347ab659e1fea27b932a5d9882e59cf` and `01c036bfdd61936c7b4ace677218d5281f2cc991b6fb785f85fcc9ae842a2e5b`.

What Is This (date missing) moved one live inline script of 115,166 raw and 26,210 gzip bytes into a checked template whose emitted `main.js` is 125,845 raw and 28,367 gzip bytes, an increase of 10,679 raw bytes (9.3%) and 2,157 gzip bytes (8.2%), measured at `ef41b9dc` with `gzip -9 -n`. The source inline page has the same blob at `041ac4ce` and combined base `3c10f390`. The generated report description is a host-only mirror of the frozen v001 type in `what-is-this-boundary`. The generator's Linux normal/build dependency tree has 42 unique packages at the combined base and 43 with this owner. The cargo-produced `what_is_this.wasm`, rebuilt from one checkout path and target with one cargo home and toolchain, is 2,215,960 raw and 525,830 gzip bytes at base `3c10f390` (SHA-256 `b0381f643cbe38cb554d3a93300f03d22488ebf38fa090b6f61150c8899633b5`) and 2,215,960 raw and 525,828 gzip bytes at `ef41b9dc` (SHA-256 `954a04312404892d214af2b82dfe0346e3a301fb5f41894c6bbeed55c9363aec`). Only the custom `name` section differs in cargo's output. All other section payload digests match. Binding both with the same `what_is_this` output name gives byte-identical shipped `_bg.wasm` files of 1,122,748 bytes (SHA-256 `cd2b4c3d820ed0d8123e971b299c4dce8c989c63c33c923900bd33da905d743d`).

Julibrot emitted module sizes, measured 2026-11-29 at `70533b1a1698e4189fadaaca10571617a9a70299` against `041ac4ce05a8b1491bc8a9a33ac7ba4cab32cdee`, are `lab.js` 22,002 to 14,023 raw bytes and 7,308 to 3,419 gzip bytes, `main.js` 28,459 to 25,523 raw and 8,955 to 6,687 gzip, `worker.js` 848 to 1,663 raw and 429 to 683 gzip, and the drive's former inline script 5,354 to emitted `drive.js` 5,738 raw and 2,119 to 1,892 gzip. Gzip figures use `gzip -cn` over each source or emitted file. The drive source is the body of its module script element. `lab.js` and `main.js` shrink mainly because `tsc` strips their extensive source comments, even with new runtime guards. The new TypeScript annotations emit no bytes. `worker.js` grows because it checks the imported wasm namespace and message shape. `drive.js` grows because its former inline body gains checked import, row, options, DOM and failure boundaries, including the retained `requireNewScene` option.

The Julibrot wasm was rebuilt from one checkout and target directory with the pinned toolchain at combined base `d7141b3663d880b1cb3ef004d44a55984c8b0865` and source commit `70533b1a1698e4189fadaaca10571617a9a70299`. Its sizes and digests match the earlier comparison against `041ac4ce`. Cargo's raw output changed from 7,731,929 to 7,735,142 bytes (SHA-256 `f070587d3ad4b6eb03be3ccf8035294142eb5856453bac1ff38b3842a310207e` to `dabc6399456418b13bb0ff6c106bf9139e6b5ec22210a328f62e51e6b168a5ae`). Running the same `wasm-bindgen --target web` on both raw files produced bound wasm of 6,488,053 to 6,489,754 bytes (SHA-256 `f15256edc7449049815f55713c3d281c5bac737d756e4845ea6d29d519ece1ff` to `d731c1cc754854a6a3d45c15c0bf4de28fcabdc2be62c9ab8efe3888988d7e80`), or 1,766,027 to 1,765,034 gzip bytes. Of the 1,701 bound-byte increase, the name section adds 2,892 bytes as types move to a new defining-crate path and saved-view methods become application adapters. The code section shrinks 1,191 bytes, the type section shrinks 12, and the function section adds 12. Import, export, element and data indices also change without changing those sections' lengths.

The hub, landings, Heap and Layer comparison measures seven templates at 2,032 source lines on `08c8c738f70a7fdab5e0cf0902a194d4df635108` (2026-11-29), compared with 1,789 script lines in the replaced surfaces at `041ac4ce`. Compiler-emitted modules measure `hub.js` 20,188 raw/5,588 gzip bytes, Arena `landing.js` 1,373/527, League `landing.js` 11,839/3,362, Heap `index.js` 21,510/5,725, `bench.js` 13,206/3,738 and `spike.js` 4,200/1,455, and Layer `index.js` 14,845/4,177. The totals are 87,161 raw and 24,572 gzip bytes. The Julibrot oracle's 314 inline lines account for the difference from the earlier eight-surface row and remain outside this conversion. On the comparison Linux base `adf713f2a3e12639bf72ce4da6970818d5469bae`, the generator's normal/build dependency closure has 44 distinct packages. The light-boundary conversion has 46, with no `wgpu`, `wgpu-core`, `naga`, `winit` or `ember-engine` in either. An earlier application-linked conversion measured 91 against its then-base of 33 packages at `041ac4ce`. Those figures are not a like-for-like comparison with this updated base. Built on one checkout path, target directory and pinned toolchain with one combined release command, raw Heap wasm measures 5,797,178 bytes with SHA-256 `cce2812674bb97e81dd4ad15196ded8dbfb45c98ad34c8ff75221e9324d53014` at the comparison base and 5,804,729 bytes with `e984027673ada80b511d3502b650109be5e9425ca575ea887641bf9dc865e647` at the converted source. Layer measures 5,254,501 bytes with `22bc3cb92e7212b1892903ce86a454b0c0302fa6d73d2aba7529f04ef86b41d9` and 5,257,382 with `473382b12f9c36b578c29381b110d48d8815fc62ffd497a95fee1e7bded89311` respectively. Julibrot measures 7,735,142 bytes with `dabc6399456418b13bb0ff6c106bf9139e6b5ec22210a328f62e51e6b168a5ae` and 7,742,249 with `adcf42817e454f5dd534955039e730525a428e5f4e0e40e5f0752ae67114006b` respectively. The cold wall of adding Heap and Layer wasm builds to continuous integration remains unmeasured. Restoring 22 fixed text fields to borrowed static strings removed avoidable owned-string conversions and per-frame or per-batch clones. Nine target-sized count fields remain 32-bit with checked conversions because the derive rejects target-dependent integers. Moving data and pure arithmetic across crate boundaries and workspace feature unification can also affect code layout. No claim about the exact source of every wasm byte follows from the sizes alone.

</details>

### Tool costs

The units matter. Moving serialized callbacks to separate files lowers the apparent Node cost. Including those browser modules reverses the result for the trailer and v22–v25 tools. For v31, 21,000 additional raw bytes across tools and the asset module cost only 33 bytes in the sum of individually compressed files.

<details>
<summary>Per-family comparisons and supporting measurements</summary>

League tools at `95d74b52c3ad821868fafe127c2dc00d43d43300` (date missing) were compared with `95e1f8c7f70d675bf37b66068b1d4fe580e4dff9`. The 19 files went from 3,895 lines to 4,272 plus a 66-line type helper. The conversion record also names `69431544a3699865075bed692fe4b7f97fb90337`. A separate source-only exercise serialized 250 callbacks and found no free reference outside the page globals and each callback’s scope. This did not exercise a browser.

Against combined base `95e1f8c7f70d675bf37b66068b1d4fe580e4dff9`, the Linux normal/build package closure of `ember-webgen` grows from 46 to 47 unique packages with `league-bridge` at `95d74b52c3ad821868fafe127c2dc00d43d43300`. The League application and native device stack remain outside it. From the same checkout path, target and pinned toolchain, the standalone League release wasm changes from 15,942,401 bytes (SHA-256 `bf32a8bfee1c8b7c02edbc17f6751b7a061b712934329035e8018266f19b4736`) to 15,942,882 bytes (SHA-256 `a7bab945bd6088f272df6d5a379552c4eab57893ecbe53a7e90365b4557f9b75`), an increase of 481 bytes. A combined release build of all nine web packages at `95d74b52c3ad821868fafe127c2dc00d43d43300` emits a 16,057,320-byte League wasm (SHA-256 `672b590879cdd3d54996f7f0e5b1abda9816b98d793d39e90b91b64fa3f7bffa`). Its unified feature set makes that output a separate measurement from the standalone comparison.

League Node16 module sizes (raw/gzip bytes, `gzip -n`) compare the original scripts at `95e1f8c7f70d675bf37b66068b1d4fe580e4dff9` with the emitted modules on `95d74b52c3ad821868fafe127c2dc00d43d43300`. The generated `browser-types.cjs` helper has no base file. The server compatibility suite was CommonJS at base and emits an ES module in this comparison.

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

Trailer and v22–v25 sizes were measured on 2026-11-30 at source commit `22cefcdcec841409b60da0b10f58559d213045c4` against the eleven CJS files at `e95f31e8db89d9cc7a6c881c14bfabb5dba25352`, using per-file Node gzip. The old files total 2,274 lines, 124,753 raw and 46,358 gzip bytes. The eleven emitted Node modules total 108,618 raw and 37,790 gzip bytes. Their raw/gzip bytes are shown here for trailer `make-captions` 2,566/1,022, `title-card` 2,859/1,331, `contact-sheet` 2,787/1,328, `probe-look` 5,761/2,172 and `capture-gameplay` 16,319/5,174, v22 `browser-environment-smoke` 7,705/2,895, v23 `browser-grips` 11,833/4,282, v24 `network-smoke` 8,681/2,895 and `browser-ads` 16,185/5,498, v25 `network-harbor` 16,848/5,092 and `browser-harbor` 17,074/6,101. The seven additional emitted browser callback modules total 38,158 raw and 11,896 gzip bytes, broken down as trailer `contact-sheet` 101/110, `probe-look` 5,414/1,435 and `capture-gameplay` 7,096/2,025, v22 `browser-environment` 2,969/1,101, v23 `browser-grips` 2,700/1,054, v24 `browser-ads` 9,336/2,991, v25 `browser-harbor` 10,542/3,180. The combined eighteen runtime modules total 146,776 raw and 49,686 gzip bytes. The eight emitted Node test templates are unshipped.

The v28 and v29 source comparison at `55ee1911` recorded 2,499 lines for eleven scripts and 2,746 for the corresponding templates plus ten shared type lines (date missing). The bound Arena wasm was built from the same checkout path and target at combined base `3e62ea6448c9e2624dc40f7bdc28c57214f5db00` and source `6c16c6667d517484a0239aa698643a63a094c136` on 2026-11-29. It is byte-identical at both revisions at 44,328,253 raw bytes, 34,307,549 gzip bytes with Python gzip level 9 and zero modification time, SHA-256 `0804f85aecbd465c0f1eb43138cae9bcbd2350501e54586bc507b2f463ee598e`.

The v28 and v29 sizes were measured on 2026-11-29 at earlier source `6c16c6667d517484a0239aa698643a63a094c136` against combined base `3e62ea6448c9e2624dc40f7bdc28c57214f5db00`. Each pair is original→emitted raw bytes and original→emitted gzip bytes, using Python gzip level 9 and zero modification time. For v28 the figures are `browser-controls.cjs` 33,148→33,679 and 9,486→8,848, `public-release.cjs` 4,273→4,498 and 1,758→1,741, `settings.test.cjs` 6,372→6,248 and 2,200→2,088. For v29 they are `browser-harbor.cjs` 23,835→25,382 and 8,615→8,315, `browser-parkour.cjs` 34,032→34,638 and 9,753→9,114, `network-parkour.cjs` 20,847→21,542 and 6,869→6,435, `public-release.cjs` 5,048→5,194 and 2,114→2,061, `publish-arena.cjs` 8,987→8,727 and 3,323→3,093, `release-book.cjs` 4,357→4,548 and 1,935→1,820, `release-book.test.cjs` 4,295→4,738 and 1,338→1,463, `settings.test.cjs` 6,372→6,248 and 2,201→2,089. The eleven commands total 151,566→155,442 raw bytes and 49,592→47,067 gzip bytes. The later source `14d32c48c7e70f5f6883372a0465baf9deb56673` has identical eleven tool templates and emitted bytes.

The v30 comparison covers ten tracked v30 CommonJS tools at `041ac4ce05a8b1491bc8a9a33ac7ba4cab32cdee` on 2026-11-28 with 2,174 lines and 134,871 raw source bytes. Their ten checked templates at `1060432b71e7c2ac13338cec678d240fa82c6367` on 2026-11-29 have 2,481 lines and 161,411 raw source bytes, an increase of 307 lines and 26,540 bytes. The hand-written DOM-free host declaration rendered into both projects adds a separate 10-line, 632-byte template. Rendered at that source commit and emitted by `tsc -p tsconfig.node.json`, the ten runnable `.cjs` files total 137,057 raw and 41,598 gzip bytes. The raw/gzip pairs are `browser-killshot` 48,093/12,402, `browser-supplies` 25,761/8,520, `network-killshot` 21,297/6,354, `public-release` 6,229/2,310, `publish-arena` 7,636/2,810, `release-book` 4,354/1,736, `release-book.test` 4,622/1,442, `release-scope` 2,867/1,013, `release-scope.test` 3,472/1,209 and `settings.test` 12,726/3,802. Gzip figures use Python `gzip.compress` with zero modification time. With the same checkout, target and pinned nightly toolchain, Cargo's `arena.wasm` was 45,676,145 bytes at base and 45,676,144 bytes at the source commit, with SHA-256 `cc7d893d72e109c29ee2d2c5d671a80dfc6f28c962496a554d8e595bc73e5f39` and `5a496b42f30a6d3bcc03341e76c8a328556bfbe22af97aff88e806a17c3e7a79`. Running the same `wasm-bindgen --target web --no-typescript --out-name arena` on both produced byte-identical `arena_bg.wasm` of 44,333,085 bytes, SHA-256 `cf520327e337e816da358064acec1fb1afac75d4bd0a58403ae17b283f2dce28`.

The live host module's emitted `hosts.js` at the v30 source commit and at base is byte-identical on the pinned Node toolchain at 15,494 bytes, SHA-256 `ba82b818ebcb264f70c843f00859ec74101e02be314714dd944eda44de5940c5`.

The v31 and asset comparison was measured on 2026-11-30 at source commit `5a6be807eb053fbd7a7812ad982e7d6893370718` against `728df0095898b5987422632a403b5a7697ad5466`. The 13 original tool files measured 3,244 lines and 197,938 raw bytes, and the generated asset source measured 33 lines and 1,027 bytes. Their checked templates measure 3,806 lines and 237,746 bytes, plus a 34-line, 1,114-byte asset template. The 13 emitted CommonJS tools measure 218,904 raw and 59,000 gzip bytes. The emitted voice module measures 1,061 raw and 440 gzip bytes. Together they measure 219,965 raw and 59,440 gzip bytes against 198,965 raw and 59,407 gzip bytes for the 14 originals, or 21,000 more raw and 33 more gzip bytes. Files were compressed independently by Python `gzip.compress` at level 9 with modification time zero.

</details>
