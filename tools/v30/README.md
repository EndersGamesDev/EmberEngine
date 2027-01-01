# Killshot v30 release tools

This directory served the Killshot-branded Arena v30 release on protocol 23, covering browser controls and supply rendering, multiplayer killshot behavior, settings, scoped publication, release-book transitions, public-byte proof, and an isolated Windows server swap.

Follow the [typed tool recipe](../README.md#running-the-typed-tools) and use the emitted files under `target/web-generated/node-js/tools/v30/`. The v30 drivers belong to the general Node project (`tsconfig.node.json:10–29`). Offline suites cover the book, publication scope and settings (`deploy/tests/test-typescript.sh:1818–1819,1843`). Browser and network runs still need the corresponding v30 client and server. `publish-arena.cts.j2:17–30,87` limits preparation to eight paths (`release-scope.cts.j2:4–8`) and refuses direct push. `public-release.cts.j2:25–38,86` checks deployed bytes and a read-only welcome separately from gameplay. Its historical publisher checks for protocol 23 in the source (`publish-arena.cts.j2:42`). Compiling the command against the current tree cannot make that tree a v30 publication input (`crates/arena-core/src/proto.rs:249`).

`PUBLISHING.md` is the operational release contract and `WEB-HUD.md` defines telemetry, controls, and presentation ownership; both preserve the internal `arena` identity while naming the player-facing v30 release Killshot.
