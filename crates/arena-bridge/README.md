# Arena bridge

`arena-bridge` owns the client-facing online configuration and HUD snapshot records. The Arena client keeps configuration policy, match-state projection and DOM publication; this crate supplies only the Serde shapes and host-side boundary metadata used to generate TypeScript declarations.

The crate belongs to the `arena` release series and is usable by both native and wasm clients. Its boundary derive is host-only so declaration generation does not pull the renderer, input or audio stacks into `ember-webgen`.
