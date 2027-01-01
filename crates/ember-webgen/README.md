# Typed web generator

This native generator produces the declaration, schema and compiler inputs for the [typed web stages](../../docs/plans/typed-web-study.md). Its [registration feeds](src/lib.rs) (lines 2056–2107) include small data crates for clients and labs. Keep browser dependencies out of the generator when the data description alone will do.

From the repository root, run `cargo run --locked -p ember-webgen --release -- --out "target/web-generated/$SOURCE_SHA"` with `SOURCE_SHA` set to the current commit. The binary uses `EMBER_SOURCE_SHA` when supplied and otherwise `git rev-parse HEAD`. The directory's last component must match the nonempty identifier (`src/main.rs:10–22,36–63`). See [compilation](../../docs/plans/typed-web-study.md#generation-and-compilation) for the additional wasm inputs and separate compiler roots.

## Adding a consumer

Register the embedded source, output and required imports together (`src/lib.rs:19–230,2121–2226`). The [templates](templates/) generate declarations and a consumer for the type checker. Handwritten behaviour contains no template expressions. Keep one final newline and omit trailing horizontal space so normalization preserves the body (`src/lib.rs:2676–2684`, `tests/generation.rs:759–837`). Deployment stamps belong to assembly. The emitted loader reads its stamp at runtime (`web/loader.ts.j2:149–166,314`).

The declaration template uses named properties without a catch-all index signature. Structural values can carry extra keys while object literals retain excess-property checks. For bidirectional models the bare alias gives the input view and emitters can name the output view. The catalog supplies `GameId`. The four address-book keys for address, protocol, version and commit determine which IDs qualify for `ServerGameId` (`templates/declaration.d.ts.j2:1–24`, `src/lib.rs:2275–2287,2364–2392`). The [boundary crate](../ember-boundary/README.md) owns the representation rules.

## Diagnosing drift

Pipe compiler output through `cargo run --locked -p ember-webgen -- --map-diagnostics` to see tracked template coordinates beside rendered coordinates. The adjacent maps leave the generated preamble unmapped (`src/main.rs:10–33`, `src/lib.rs:1982–2030,2167–2194`).

The manifest lists generated files with sizes, SHA-256 digests, compiler copies, source provenance and wide fields. It excludes itself (`src/lib.rs:1689–1722,1879–1953`). The [tests](tests/) compare deterministic output, golden bytes, counts, catalog validity, written files and maps (`tests/generation.rs:18–163,759–857`). A changed catalog union can require a new `ts__ember-boundary.d.ts.golden` even when the template text is unchanged. Check which IDs changed before updating that expectation.
