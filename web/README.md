# Web site

Edit the launcher, catalog, shared modules, game pages and browser labs here. The [typed web design](../docs/plans/typed-web-study.md#current-surfaces) maps templates to their Rust inputs, independent checks and publication paths. See [deployment](../deploy/README.md) for assembly, [hosts](../docs/hosts.md#5-how-a-page-picks-a-host) for routing and [versioning](../docs/versioning.md#series-and-crates) for retained pages.

## Loading a live game

`loader.ts.j2:149–172,306–329,654–696` reads the deploy stamp from its own import URL at runtime. `emberLoad` starts the [rules](../crates/ember-loader/README.md), game glue import, catalog lookup and optional discovery in one turn. Discovery can use the catalog protocol before game initialization. The game wasm request waits for the rules so the loader can choose between counting the response and giving the URL directly to the glue. If the rules fail, the latter path gives a simple loading line without progress numbers (lines 355–426,636–645).

The catalog has a four-second default timeout. The counting path can start with an unencoded `Content-Length` and take the catalog's decoded total while the download is open (lines 439–462,523–545). The rules reject unsafe totals and drop a total the received bytes exceed (`crates/ember-loader/src/phase.rs:373–377` and `progress.rs:74–75`). [Retained downloads](../docs/plans/download-progress.md#the-edit-and-the-helper) use a separate helper.

Events carry `phase`, `status`, `elapsedMs`, `phaseMs`, `stalled`, `stalledMs` and `text`. Inapplicable measurements or failure details (`loaded`, `total`, `percent`, `rateBps`, `etaMs`, `reason`, `detail`) are omitted (`crates/ember-loader/src/event.rs:77–129,140–189`). Host events add nullable `host` and `proto`, arrays `candidates` and `wrongProto`, and boolean `provisional` (`loader.ts.j2:464–471`).

The first discovery settles before start. A numeric `proto_version()` supersedes the provisional protocol. With a start callback the loader also awaits a callable `ember_renderer_ready` before ready. An empty or contradicted host choice gets another pass. With working rules the playable result precedes that pass and the page can receive host events. Without them the loader waits for the retry. `hostSettled` resolves to the same fields as the initial view, `{ host, candidates, wrongProto, proto, book }`, with the final choice (lines 703–794). The real loader cases in [the emitted suite](loader.test.mts.j2) depend on built bindings and wasm (lines 862–867,903).
