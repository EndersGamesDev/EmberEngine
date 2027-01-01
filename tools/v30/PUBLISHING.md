# Killshot v30 scoped publication

Rebuild from the intended clean checkout before invoking the emitted tools. Follow the [typed tool recipe](../README.md#running-the-typed-tools) including the web project, because `release-book.cts.j2:48–53` imports emitted `hosts.js`. Use prebuilt staging to preserve tested packages. Stop on failure because stale copies can survive under `target`. The historical preparation below requires a protocol 23 source tree and that exact revision's tested wasm (`publish-arena.cts.j2:33–44`). Today's protocol 24 source (`crates/arena-core/src/proto.rs:249`) cannot satisfy that condition.

These retained tools prepare the historical GitHub Pages release, not a new hosting service. Internal game identity and bundle names remain `arena`; the player-facing title is **Killshot**, release v30, protocol23. They no longer publish remotely because current release assets and Pages deployments are created by the tag workflows.

See the [inherited v29 constraints](../v29/README.md). Run Node at Idle priority. Preparation uses existing packages and services. Keep any server swap separate and preserve the running tunnel and peer services. The tool changes only the legacy Arena book fields while leaving host and mirror lists intact (`release-book.cts.j2:88–94`).

## Offline gates

Run `node --test target/web-generated/node-js/tools/v30/release-book.test.cjs target/web-generated/node-js/tools/v30/release-scope.test.cjs`. The tests use low priority and local fixtures for mirror rotation, stale metadata, exact live identity, ambiguous commits, peer fields, frozen v29 history, launcher fallback and the eight allowed paths (`release-book.test.cts.j2:3–60`, `release-scope.test.cts.j2:3–61`). The [generator](../../crates/ember-webgen/src/lib.rs) registers ten templates including three tests (lines 701–797). Each of the seven other emitted modules can be checked with `node --check`. Actual preparation fetches refs, probes servers and retains a temporary worktree (`publish-arena.cts.j2:43–54,64–75,101–109`).

## Historical preparation

Record the full clean source revision and tested `web/pkg/arena_bg.wasm` SHA256 during the build/QA. After that exact source is current main and an approved server deployment answers protocol23 with its exact commit and revision-count version, run `node target/web-generated/node-js/tools/v30/publish-arena.cjs --build-commit=<full-SHA> --wasm-sha256=<tested-SHA256>` to prepare only. The operator supplies build provenance; the publisher verifies the supplied revision/hash but cannot prove how the compiler produced those bytes. The source checkout must be completely clean, including untracked files.

The Pages base must have v29 as the sole live Arena version and one v29 launcher fallback. The source catalog preserves the Arena ID and archived metadata, names Killshot, adds v30 with protocol 23 and retires v29. The eight allowed changes cover the root launcher, catalog, version stamp, legacy server fields (`ws`, `proto`, `v`), v30 HTML, settings, glue and wasm. Preparation checks that the initial sparse index matches the full base tree and that the resulting tree preserves the selected peer and frozen subtrees (`release-scope.cts.j2:4–48`, `publish-arena.cts.j2:64–95`). Bound mirror discoveries stay out of `hosts` so a new listing cannot hide a later rotation (`release-book.cts.j2:59–69,88–94`).

Preparation rechecks source, artifact, host and remote revision, writes `web/version.json` and `target/killshot-publish/results.json`, and leaves the worktree available without publishing (`publish-arena.cts.j2:81–109`). Its report has `pushed: false`.

## Public proof

`node target/web-generated/node-js/tools/v30/public-release.cjs` requires a historical successful publication report with a Pages commit. The preparation report above cannot supply it. The verifier checks the parent and tree, committed build stamp and client bytes, wasm and settings hashes, HTML cache token, catalog, peer and v29 files, book, launcher and read-only Welcome. Results default to `target/killshot-public/results.json` (`public-release.cts.j2:15–25,43–88`). Gameplay, inventory, reload presentation and multiplayer modes need separate observations.
