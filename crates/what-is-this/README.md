# What Is This diagnostic client

`what-is-this` is the browser diagnostic client that measures CPU, floating-point, memory, WebGL2 presentation, and selected Julibrot workloads, then derives a deterministic evidence-backed personality from the report. It does not measure GPU compute or GPU memory bandwidth.

The wasm page consumes its inventories, progress, status, and verdict JSON; canonical submission uses `ember-client-net` and the frozen `ember-game-what-is-this-v1` contract rather than inventing a second report schema. The host-only [`what-is-this-boundary`](../what-is-this-boundary/README.md) crate mirrors the frozen report payload for generated browser declarations; this client's Rust test serializes representative frozen values through its schema and back, including nested populated fields, so the frozen slot stays untouched.

The rlib keeps kernel inventories, report interpretation, and page contracts testable natively, while the WebGL2 canvas path remains wasm-only and uses the engine renderer.

The shared device floor and measurement cautions live in [`../../docs/minimum-requirements.md`](../../docs/minimum-requirements.md) and the relevant GPU/Julibrot design records; repository layering remains governed by [`../../CLAUDE.md`](../../CLAUDE.md).
