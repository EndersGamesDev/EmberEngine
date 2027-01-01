# ember-loader

The shared browser loader: the rules a live page follows while its game arrives.

The catalog gives the page a preliminary game protocol before the bundle can report its own. This lets discovery start during loading and the page show progress while the host choice is still provisional (`web/loader.ts.j2:654–724`).

This crate owns the load's rules and nothing else: the phase machine, the download arithmetic, the stall test and the one line each event carries. It holds no socket, opens no request and touches no DOM. `web/loader.ts.j2` is the checked browser input and output — discovery through `web/hosts.ts.j2`, the counting fetch, the compile, and the call into the game's own wasm-bindgen glue — and its emitted module drives this machine with the clock as it goes.

Retained pages use the smaller typed `web/wasm-progress.ts.j2` adapter for only the download phase. Its wording follows this crate's `text.rs`; `tests/wasm-progress-lines.json` is read by native text tests and the emitted helper's Node suite to check the same byte, stall and completion lines. The adapter does not invoke this crate in the browser or replace the live page loader.

The split is what makes the rules testable: a test here is a list of calls and timestamps with no browser anywhere, and `cargo test -p ember-loader` runs natively with only `ember-boundary` and Serde. The browser bindings are behind `cfg(target_arch = "wasm32")`, so a native build of the workspace compiles the rules and descriptors alone.

Each drive call carries the page clock so the driver can replay queued events with their original timestamps once the rules arrive (`web/loader.ts.j2:355–426`). The [browser sequence](../../web/README.md#loading-a-live-game) explains why discovery can begin before the counted game fetch.

Host discovery can fail without ending the bundle track. A player can still play offline. A bundle failure ends the load because the game cannot start (`web/loader.ts.j2:483–521,691–705`).

The machine does not trust its driver. Every call is checked against the state the load is actually in, and an out-of-order drive produces a visible refusal rather than a percentage computed from a download that had not started.

## Layering

The platform crate has no game or engine dependency. The assembler shares a root loader bundle across live games (`deploy/deploy-pages.sh:499–518,1032–1036`).

## Building

The deploy builds it with the game bundles:

```text
cargo build --target wasm32-unknown-unknown --release -p ember-loader --lib
wasm-bindgen --target web --out-dir web/pkg target/wasm32-unknown-unknown/release/ember_loader.wasm
```

Treat the size of `ember_loader_bg.wasm` as a budget. Every page that uses this loader pays for those bytes on its startup path (`web/loader.ts.j2:413–426,671–675`).

The page-side half, its events and the fallback when this bundle cannot be loaded are described in [`../../web/README.md`](../../web/README.md); the host model it defers to is [`../../docs/hosts.md`](../../docs/hosts.md).
